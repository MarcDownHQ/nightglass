"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

SETUP = SCENE + """
localStorage.interface = '"tv"';
window.commands = [];
const answer = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = (command, args) => {
  if (command === 'mpv_command') commands.push(args.args[0]);
  return answer(command);
};
"""


def press(page, key):
    """Forgets the commands before: opening a channel stops the last one too."""
    page.evaluate("commands.length = 0")
    page.keyboard.press(key)


def expect_stopped(page, channel):
    expect(page.locator(".hud")).to_have_count(0)
    expect(page.locator(".watching")).to_have_count(0)
    expect(page.locator(".rail .now")).to_have_count(0)
    assert page.evaluate("commands") == ["stop"], page.evaluate("commands")
    expect(page.locator(".channel:focus")).to_contain_text(channel)


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SETUP)
    page.goto("https://app.invalid/")

    # Back over the bare picture stops the channel, and the focus is on the one zapped to.
    page.locator(".channel", has_text="City Lights").click()
    expect(page.locator(".hud")).to_contain_text("City Lights")
    page.keyboard.press("ArrowDown")
    expect(page.locator(".hud")).to_contain_text("Studio One")
    press(page, "Escape")
    expect_stopped(page, "Studio One")

    # Back closes the controls first. Their Stop button leaves at once.
    page.keyboard.press("Enter")
    expect(page.locator(".hud")).to_contain_text("Studio One")
    page.keyboard.press("Enter")
    stop = page.get_by_role("button", name="Arrêter la lecture")
    expect(stop).to_be_visible()
    press(page, "Escape")
    expect(stop).to_have_count(0)
    assert page.evaluate("commands") == []
    page.keyboard.press("Enter")
    page.keyboard.press("ArrowRight")
    page.keyboard.press("ArrowRight")
    page.keyboard.press("ArrowRight")
    expect(stop).to_be_focused()
    press(page, "Enter")
    expect_stopped(page, "Studio One")
    browser.close()
    print("TV Back passed")
