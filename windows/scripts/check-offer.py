"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

SETUP = SCENE + """
replies.automation.NG_SECTION = 'HOME';
replies.recordings = [];
replies.app_updates_enabled = channel === 'direct';
window.updateChecks = 0;
const events = {};
const bridge = window.__TAURI_INTERNALS__;
bridge.transformCallback = cb => cb;
bridge.invoke = async (command, args) => {
  if (command === 'plugin:updater|check') window.updateChecks++;
  if (command === 'plugin:event|listen') {
    events[args.event] = args.handler;
    return 1;
  }
  if (command === 'access') {
    if (args.operation === 'pair') window.pairing = {code:'ABCD-EFGH', url:'https://nightglass.marcdown.dev/activate/', expires:0};
    if (args.operation === 'cancel') window.pairing = null;
    return {channel, access:window.owned ? 'owned' : window.expired ? 'expired' : 'available', ends:0, price:'€4.99', busy:false,
            status:args.operation === 'share' ? 'invalid' : 'ready',
            canTrial:!window.expired, pairing:window.pairing, site:'nightglass.marcdown.dev'};
  }
  return replies[command] ?? null;
};
"""


def check(browser, channel, locale, tv=False):
    page = browser.new_page(viewport=dict(width=1280, height=720) if tv else dict(width=760, height=500), locale=locale,
                            user_agent="Macintosh Mac OS X", reduced_motion="reduce")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(f"const channel = '{channel}';" + SETUP)
    if tv:
        page.add_init_script("""localStorage.interface = '"tv"';""")
    page.goto("https://app.invalid/")
    if channel == "apple":
        page.locator("header .access").press("Enter")
    dialog = page.get_by_role("dialog")
    expect(dialog).to_be_visible()
    page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))")
    assert page.evaluate("window.updateChecks") == (1 if channel == "direct" else 0)
    if channel == "apple":
        expect(dialog.locator("input")).to_have_count(0)
    buttons = dialog.locator(".offer button")
    expect(buttons).to_have_count(4 if channel == "apple" else 3)
    controls = dialog.locator(".offer button, .offer input")
    if not tv:
        page.keyboard.press("Shift+Tab")
        expect(dialog.locator(".close")).to_be_focused()
    for i, button in enumerate(controls.all()):
        if not tv:
            page.keyboard.press("Tab")
        elif i:
            page.keyboard.press("ArrowRight" if i == 1 else "ArrowDown")
        if i == 2 and channel == "direct":
            page.keyboard.type("test")
        expect(button).to_be_focused()
        assert button.evaluate("""button => {
          const body = button.closest('.body');
          const frame = body.getBoundingClientRect();
          const rect = button.getBoundingClientRect();
          const style = getComputedStyle(button);
          const ring = parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset);
          return ring > 0 && body.scrollWidth === body.clientWidth &&
            Math.min(rect.top - frame.top, frame.bottom - rect.bottom,
                     rect.left - frame.left, frame.right - rect.right) >= ring;
        }""")
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    page.close()


def check_remote_after_trial(browser, locale):
    page = browser.new_page(viewport=dict(width=1280, height=720), locale=locale,
                            user_agent="Mozilla/5.0 (Linux; Android 14; TV)", reduced_motion="reduce")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script("const channel = 'direct'; window.expired = true;" + SETUP)
    page.add_init_script("""localStorage.interface = '"tv"'; replies.device_form = 'tv';""")
    page.goto("https://app.invalid/", wait_until="networkidle")
    dialog = page.get_by_role("dialog")
    buy = dialog.locator(".offer button.primary")
    expect(buy).to_be_focused()
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Enter")
    expect(dialog.get_by_text("ABCD-EFGH")).to_be_visible()
    expect(dialog.locator(".offer button")).to_be_focused()
    page.keyboard.press("Enter")
    expect(buy).to_be_focused()
    page.close()


def check_phone_buyer(browser, locale):
    page = browser.new_page(viewport=dict(width=402, height=874), locale=locale, reduced_motion="reduce",
                            user_agent="Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script("const channel = 'apple'; window.owned = true;" + SETUP)
    page.add_init_script("""localStorage.interface = '"phone"'; replies.device_form = 'phone';""")
    page.goto("https://app.invalid/")
    french = locale.startswith("fr")
    page.get_by_role("button", name="Plus" if french else "More", exact=True).click()
    page.get_by_role("button", name="Réglages" if french else "Settings").click()
    page.get_by_role("button", name="Accès à la lecture" if french else "Playback access").click()
    offer = page.locator(".offer")
    expect(offer.locator("input")).to_have_count(0)
    offer.get_by_role("button").click()
    expect(offer.get_by_role("status")).to_contain_text("confirmer cet achat" if french else "could not confirm this purchase")
    page.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for lang in ("en-GB", "fr-FR"):
        for distribution in ("direct", "apple"):
            check(browser, distribution, lang)
        check(browser, "direct", lang, tv=True)
        check_phone_buyer(browser, lang)
        check_remote_after_trial(browser, lang)
    browser.close()
    print("Playback offer focus passed")
