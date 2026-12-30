"""Run after npm run build with Playwright, Chromium headless shell, fonttools and brotli."""
import json

from fontTools.ttLib import TTFont
from playwright.sync_api import expect, sync_playwright

from built_app import DIST, SCENE, serve

SETUP = SCENE + """
replies.automation.NG_SECTION = 'SOURCES';
replies.plugins = {dir: '', plugins: []};
replies.providers = [{id:'xtream', name:'Xtream', presets:[], fields:[
  {key:'server',kind:'url',label:'Server',required:true},
  {key:'username',kind:'text',label:'Username',required:true},
  {key:'password',kind:'secret',label:'Password',required:true}
]}];
replies.sources_load = [{id:'one',name:'Test',provider:'xtream',
  config:{server:'https://example.test/',username:'example',password:crypto.randomUUID()}}];
const invoke = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = async (command, args) => {
  if (command === 'parse_location') return args.input;
  if (command === 'sources_save') {
    window.kept = args.sources[0].config.password === replies.sources_load[0].config.password;
    window.savedAddress = args.sources.at(-1).config.server;
  }
  return invoke(command, args);
};
"""


def paste(page, address):
    page.evaluate("""address => {
        const data = new DataTransfer();
        data.setData("text/plain", address);
        document.activeElement.dispatchEvent(new ClipboardEvent("paste", {clipboardData:data, bubbles:true, cancelable:true}));
    }""", address)


def shows(board, value, prefix=None):
    expect(board.locator(".value input")).to_have_value(value)
    if prefix:
        expect(board.locator(".value span")).to_have_text(prefix)
    else:
        expect(board.locator(".value span")).to_have_count(0)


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
        expect(backup).to_have_count(3)
        assert backup.evaluate_all("""buttons => buttons.every(b =>
            b.scrollWidth <= b.clientWidth && b.scrollHeight <= b.clientHeight)""")
        if form == "tv":
            fresh = page.locator(".side input[data-protocol]")
            expect(fresh).to_have_value("")
            expect(fresh).to_have_attribute("data-protocol", "https://")
            toggle = page.locator(".side .protocol")
            toggle.focus()
            page.keyboard.press("Enter")
            expect(fresh).to_have_value("")
            expect(fresh).to_have_attribute("data-protocol", "http://")
            page.keyboard.press("ArrowRight")
            expect(fresh).to_be_focused()
            page.keyboard.press("Enter")
            page.keyboard.type("https://example.test:9000/")
            expect(fresh).to_have_value("example.test:9000/")
            expect(toggle).to_have_text("https://")
            page.keyboard.press("Escape")
        edit.click()
    dialog = page.locator('[role="dialog"]').filter(has=page.locator("fieldset"))
    buttons = dialog.locator("footer button")
    expect(buttons).to_have_count(2)
    for button in buttons.all():
        expect(button).to_be_in_viewport(ratio=1)
    password = dialog.locator("input").last
    expect(password).to_have_value("")
    if form == "tv":
        board = page.locator("[data-tv-keyboard]")
        server = dialog.locator('input[inputmode=url]')
        protocol = dialog.locator(".protocol")
        expect(protocol).to_have_text("https://")
        expect(server).to_have_value("example.test/")
        page.keyboard.press("ArrowDown")
        expect(server).to_be_focused()
        page.keyboard.press("ArrowLeft")
        expect(protocol).to_be_focused()
        page.keyboard.press("Enter")
        expect(protocol).to_have_text("http://")
        expect(server).to_have_value("example.test/")
        page.keyboard.press("ArrowRight")
        expect(server).to_be_focused()
        paste(page, "HTTPS://http://example.test:8080/path")
        expect(protocol).to_have_text("https://")
        expect(server).to_have_value("example.test:8080/path")
        page.keyboard.press("Enter")
        entry = board.locator("input")
        expect(entry).to_be_focused()
        expect(entry).to_be_editable()
        page.evaluate("window.__ngInsets({typing:true, keyboard:300, top:0, right:0, bottom:0, left:0})")
        expect(board.locator(".keys")).to_be_hidden()
        expect(entry).to_be_in_viewport(ratio=1)
        assert entry.bounding_box()["y"] + entry.bounding_box()["height"] < 240
        page.evaluate("window.__ngInsets({typing:false, keyboard:0, top:0, right:0, bottom:0, left:0})")
        expect(entry).not_to_be_editable()
        board.locator("[data-focus-default]").focus()
        shows(board, "example.test:8080/path", "https://")
        expect(board.get_by_role("button", name="https://")).to_have_count(0)
        for direction, text in [("Left", "p"), ("Right", "q"), ("Up", "1"), ("Up", None), ("Up", "Tout effacer"),
                                ("Up", "abc"), ("Left", "Terminé"), ("Right", "abc"), ("Down", "Tout effacer")]:
            page.keyboard.press("Arrow" + direction)
            if text:
                expect(board.locator("button:focus")).to_have_text(text)
            else:
                expect(board.locator("input")).to_be_focused()
        page.keyboard.press("Enter")
        expect(server).to_have_value("")
        expect(buttons.last).to_be_disabled()
        paste(page, "https://   ")
        expect(server).to_have_value("")
        expect(buttons.last).to_be_disabled()
        paste(page, "http://https://example.test:8080/")
        shows(board, "example.test:8080/", "http://")
        expect(server).to_have_value("example.test:8080/")
        expect(protocol).to_have_text("http://")
        page.keyboard.press("Enter")
        page.keyboard.type("example.test/live")
        expect(server).to_have_value("example.test/live")
        shows(board, "example.test/live", "http://")
        page.keyboard.press("ArrowDown")
        entry = board.locator("input")
        expect(entry).to_be_focused()
        expect(entry).not_to_be_editable()
        page.keyboard.press("Enter")
        expect(entry).to_be_editable()
        for _ in range(4):
            page.keyboard.press("ArrowLeft")
        page.keyboard.type("on/")
        expect(server).to_have_value("example.test/on/live")
        page.keyboard.press("ArrowDown")
        key = board.locator("button:focus").text_content()
        assert key.isdigit(), key
        page.keyboard.press("Enter")
        expect(server).to_have_value(f"example.test/on/{key}live")
        page.keyboard.type("0")
        expect(server).to_have_value(f"example.test/on/{key}0live")
        for _ in range(5):
            page.keyboard.press("Backspace")
        expect(server).to_have_value("example.test/live")
        page.keyboard.press("Escape")
        expect(server).to_be_focused()
        page.keyboard.press("ArrowLeft")
        page.keyboard.press("Enter")
        expect(protocol).to_have_text("https://")
        page.keyboard.press("ArrowRight")
        expect(server).to_be_focused()
        for _ in range(2):
            page.keyboard.press("ArrowDown")
        expect(password).to_be_focused()
        page.keyboard.press("Enter")
        expect(board.get_by_role("button", name="https://")).to_have_count(0)
        expect(entry).to_be_focused()
        expect(entry).to_have_attribute("type", "password")
        expect(entry).to_be_editable()
        expect(board.locator(".keys")).to_be_visible()
        board.locator("[data-focus-default]").focus()
        for key in ["Enter", "ArrowUp", "ArrowUp"]:
            page.keyboard.press(key)
        expect(board.locator("input")).to_have_attribute("type", "password")
        for key in ["ArrowUp", "ArrowRight", "Enter"]:
            page.keyboard.press(key)
        shows(board, "q")
        expect(board.locator("input")).to_have_attribute("type", "text")
        expect(password).to_have_attribute("type", "password")
        for key in ["ArrowLeft", "Enter", "Escape"]:
            page.keyboard.press(key)
    else:
        expect(dialog.locator(".protocol")).to_have_count(0)
        expect(dialog.locator('input[inputmode=url]')).to_have_value("https://example.test/")
        password.fill("q")
        dialog.get_by_role("button", name="Afficher le mot de passe").click()
        expect(password).to_have_attribute("type", "text")
        dialog.get_by_role("button", name="Effacer Mot de passe").click()
    expect(password).to_be_focused()
    expect(password).to_have_value("")
    expect(password).to_have_attribute("type", "password")
    expect(buttons.last).to_be_enabled()
    if form == "phone":
        page.evaluate("document.documentElement.style.setProperty('--inset-keyboard', '560px')")
        page.wait_for_function("""() => {
            const dialog = document.querySelector('[role=dialog]').getBoundingClientRect();
            const field = document.activeElement.getBoundingClientRect();
            return dialog.bottom <= 160 && field.top >= dialog.top && field.bottom <= dialog.bottom;
        }""", timeout=2500)
    buttons.last.click()
    expect(dialog).to_have_count(0)
    assert page.evaluate("window.kept")
    if form == "tv":
        assert page.evaluate("window.savedAddress") == "https://example.test/live"
        fresh = page.locator(".side input[data-protocol]")
        fresh.focus()
        expect(fresh).to_be_focused()
        paste(page, "http://example.test:8080")
        expect(fresh).to_have_value("example.test:8080")
        page.locator(".side form input").nth(2).focus()
        page.keyboard.press("Enter")
        page.keyboard.type("example")
        page.keyboard.press("Escape")
        page.locator(".side form input").last.evaluate("""el => {
            el.value = crypto.randomUUID();
            el.dispatchEvent(new Event('input', {bubbles:true}));
        }""")
        expect(page.locator(".side .connect")).to_be_enabled()
        page.locator(".side .connect").click()
        expect(fresh).to_have_value("")
        expect(fresh).to_have_attribute("data-protocol", "https://")
        assert page.evaluate("window.savedAddress") == "http://example.test:8080"
    page.close()
    print(form, "passed")


def check_protected_fields(browser):
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.route("**/*", serve)
    page.add_init_script(SETUP + """
    localStorage.interface = '"tv"';
    replies.providers[0].fields.push({key:'playlist',kind:'location',label:'Playlist',required:false});
    replies.sources_load[0].config.server = 'https://example.test/?q=' + crypto.randomUUID();
    """)
    page.goto("https://app.invalid/")
    mixed = page.locator('.side input[inputmode=url]:not([data-protocol])')
    mixed.focus()
    page.keyboard.press("Enter")
    board = page.locator("[data-tv-keyboard]")
    expect(board.get_by_text("https://", exact=True)).to_be_visible()
    expect(board.get_by_text("http://", exact=True)).to_be_visible()
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Modifier la source").click()
    dialog = page.locator('[role="dialog"]').filter(has=page.locator("fieldset"))
    server = dialog.locator("input[data-protocol]")
    expect(server).to_have_value("")
    expect(server).to_have_attribute("type", "password")
    dialog.locator(".protocol").click()
    expect(server).to_have_value("")
    server.focus()
    page.keyboard.press("Enter")
    paste(page, "https://example.test/")
    expect(board.locator(".value input")).to_have_attribute("type", "password")
    expect(server).to_have_value("example.test/")
    page.close()
    print("TV mixed and protected fields passed")


with TTFont(next((DIST / "assets").glob("ng-icons-*.woff2"))) as font:
    assert font["glyf"][font.getBestCmap()[0xE70F]].numberOfContours > 0
with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for screen in [("tv", 960, 540), ("desktop", 500, 350), ("phone", 360, 720)]:
        check(browser, *screen)
    check_protected_fields(browser)
    browser.close()
