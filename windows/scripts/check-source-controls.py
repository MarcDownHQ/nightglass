"""Run after npm run build with Playwright, Chromium headless shell, fonttools and brotli."""
import json
from pathlib import Path
from urllib.parse import urlparse

from fontTools.ttLib import TTFont
from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
SETUP = (ROOT.parent / ".repo/scenes/live.js").read_text() + """
replies.automation.NG_SECTION = 'SOURCES';
replies.plugins = {dir: '', plugins: []};
replies.providers = [{id:'xtream', name:'Xtream', presets:[], fields:[
  {key:'server',kind:'url',label:'Server',required:true},
  {key:'username',kind:'text',label:'Username',required:true},
  {key:'password',kind:'secret',label:'Password',required:true}
]}];
replies.sources_load = [{id:'one',name:'Test',provider:'xtream',
  config:{server:'https://example.test/',username:'example',password:crypto.randomUUID()}}];
"""


def serve(route):
    url = urlparse(route.request.url)
    path = (DIST / (url.path.lstrip("/") or "index.html")).resolve()
    if url.netloc == "app.invalid" and path.is_relative_to(DIST) and path.is_file():
        route.fulfill(path=path)
    else:
        route.abort()


def check(browser, form, width, height):
    page = browser.new_page(viewport=dict(width=width, height=height), locale="fr-FR",
                            reduced_motion="reduce", user_agent="Linux" if form == "desktop" else "Android")
    page.route("**/*", serve)
    page.add_init_script(f"localStorage.interface = '{json.dumps(form)}';" + SETUP)
    page.goto("https://app.invalid/")
    if form == "phone":
        page.locator(".source .ph-icon").last.click()
        page.get_by_text("Modifier la source", exact=True).click()
    else:
        edit = page.get_by_role("button", name="Modifier la source")
        expect(edit).to_be_visible()
        page.evaluate("document.fonts.ready")
        assert edit.text_content().strip() == chr(0xE70F)
        backup = page.locator(".transfer button")
        expect(backup).to_have_count(2)
        assert backup.evaluate_all("""buttons => buttons.every(b =>
            b.scrollWidth <= b.clientWidth && b.scrollHeight <= b.clientHeight)""")
        edit.click()
    dialog = page.locator('[role="dialog"]').filter(has=page.locator("fieldset"))
    buttons = dialog.locator("footer button")
    expect(buttons).to_have_count(2)
    for button in buttons.all():
        expect(button).to_be_in_viewport(ratio=1)
    password = dialog.locator("input").last
    expect(password).to_have_value("")
    if form == "tv":
        for _ in range(3):
            page.keyboard.press("ArrowDown")
        expect(password).to_be_focused()
        page.keyboard.press("Enter")
        board = page.locator("[data-tv-keyboard]")
        expect(board.locator("[data-focus-default]")).to_be_focused()
        for key in ["Enter", "ArrowUp", "ArrowUp", "ArrowRight", "Enter"]:
            page.keyboard.press(key)
        expect(board.locator(".value")).to_have_text("q")
        expect(password).to_have_attribute("type", "password")
        for key in ["ArrowLeft", "Enter", "Escape"]:
            page.keyboard.press(key)
    else:
        password.fill("q")
        dialog.get_by_role("button", name="Afficher le mot de passe").click()
        expect(password).to_have_attribute("type", "text")
        dialog.get_by_role("button", name="Effacer Mot de passe").click()
    expect(password).to_be_focused()
    expect(password).to_have_value("")
    expect(password).to_have_attribute("type", "password")
    expect(buttons.last).to_be_enabled()
    page.close()
    print(form, "passed")


with TTFont(next((DIST / "assets").glob("ng-icons-*.woff2"))) as font:
    assert font["glyf"][font.getBestCmap()[0xE70F]].numberOfContours > 0
with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for screen in [("tv", 960, 540), ("desktop", 500, 350), ("phone", 360, 720)]:
        check(browser, *screen)
    browser.close()
