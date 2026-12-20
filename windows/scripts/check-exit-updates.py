"""Run after npm run build with Playwright and Chromium headless shell."""
import json

from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

SETUP = SCENE + """
replies.automation.NG_SECTION = 'HOME';
replies.device.tv = JSON.parse(localStorage.interface) === 'tv';
replies.app_updates_enabled = true;
replies['plugin:app|version'] = '1.0.0';
window.calls = [];
const invoke = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = async (command, args) => {
  calls.push(command);
  if (command === 'android_exit') throw new Error('test exit rejected');
  if (command === 'apk_update_check' && calls.filter(c => c === command).length === 3) {
    await new Promise(resolve => { window.completeCheck = resolve; });
  }
  if (command === 'apk_update_check' || command === 'plugin:updater|check') {
    const offer = calls.filter(c => c === command).length === 1 ? null : {version:'2.0.0', rid:1};
    return command === 'apk_update_check' ? {offer} : offer;
  }
  return invoke(command, args);
};
"""


def check(browser, form, android, width, height):
    page = browser.new_page(viewport=dict(width=width, height=height), locale="fr-FR",
                            reduced_motion="reduce", user_agent="Android" if android else "Linux")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(f"localStorage.interface = '{json.dumps(form)}';" + SETUP)
    page.goto("https://app.invalid/")
    if form == "phone":
        page.locator("header .ph-icon").last.click()
    page.get_by_role("button", name="Réglages").first.click()
    action = page.get_by_role("button", name="Rechercher des mises à jour")
    expect(page.get_by_text("Nightglass est à jour.", exact=True)).to_be_visible()
    if form == "tv":
        expect(page.locator(".settings button:focus")).to_be_visible()
        for _ in range(page.locator(".settings .line").count()):
            if action.evaluate("button => document.activeElement === button"):
                break
            page.keyboard.press("ArrowDown")
        expect(action).to_be_focused()
        expect(action).to_be_in_viewport(ratio=1)
        page.keyboard.press("Enter")
        expect(action).to_be_focused()
    else:
        action.click()
    install = page.get_by_role("button", name="Installer 2.0.0")
    expect(install).to_be_visible()
    assert page.evaluate("!calls.some(c => c.includes('install'))")
    if form == "tv":
        page.keyboard.press("ArrowDown")
        expect(install).to_be_focused()
        expect(install).to_be_in_viewport(ratio=1)
        if android:
            page.keyboard.press("ArrowUp")
            page.keyboard.press("Enter")
            expect(action).to_be_disabled()
            expect(install).to_be_disabled()
            page.keyboard.press("ArrowDown")
            expect(install).to_be_focused()
            page.keyboard.press("Enter")
            assert not page.evaluate("calls.includes('apk_update_install')")
            page.evaluate("window.completeCheck()")
            expect(install).to_be_enabled()

    def back(expected="page"):
        if android:
            result = page.evaluate("window.__ngBack()")
            if result != expected:
                raise AssertionError(f"Expected {expected}, received {result}")
        else:
            page.keyboard.press("Escape")

    pill = page.get_by_text("Appuyez à nouveau sur Retour pour quitter")
    back()
    expect(pill).to_have_count(0)
    if form == "tv":
        back()
        expect(pill).to_have_count(0)
    if form != "desktop":
        back()
        expect(pill).to_be_in_viewport(ratio=1)
        page.keyboard.press("ArrowRight")
        expect(pill).to_have_count(0)
        back()
        expect(pill).to_be_visible()
        page.evaluate("window.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape', repeat:true, cancelable:true}))")
        expect(pill).to_be_visible()
        close = "android_exit" if android else "plugin:window|close"
        assert not page.evaluate("key => calls.includes(key)", close)
        if android and form == "tv":
            page.keyboard.press("Escape")
            expect(page.get_by_text("Impossible de fermer Nightglass. Réessayez.")).to_be_visible()
            back()
            expect(pill).to_be_visible()
        back("exit")
        expect(pill).to_have_count(0)
        assert page.evaluate("key => calls.filter(c => c === key).length", close) == (1 if form == "tv" else 0)
    page.close()
    print(form, "Android" if android else "Linux", "passed")


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for screen in [("tv", True, 960, 540), ("phone", True, 360, 720),
                   ("tv", False, 960, 540), ("desktop", False, 640, 420)]:
        check(browser, *screen)
    browser.close()
