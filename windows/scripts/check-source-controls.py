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
            fresh = page.locator(".side .protocol + input")
            expect(fresh).to_have_value("")
            toggle = page.locator(".side .protocol")
            expect(toggle).to_have_text("https://")
            toggle.focus()
            page.keyboard.press("Enter")
            expect(fresh).to_have_value("")
            expect(toggle).to_have_text("http://")
            page.keyboard.press("ArrowRight")
            expect(fresh).to_be_focused()
            page.keyboard.press("Enter")
            page.keyboard.type("https://example.test:9000/")
            expect(fresh).to_have_value("example.test:9000/")
            expect(toggle).to_have_text("https://")
        edit.click()
    dialog = page.locator('[role="dialog"]').filter(has=page.locator("fieldset"))
    buttons = dialog.locator("footer button")
    expect(buttons).to_have_count(2)
    for button in buttons.all():
        expect(button).to_be_in_viewport(ratio=1)
    password = dialog.locator("input").last
    expect(password).to_have_value("")
    if form == "tv":
        server = dialog.locator(".protocol + input")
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
        # OK opens the keyboard with its row of digits; Done closes it and sends nothing.
        expect(server).not_to_be_editable()
        page.keyboard.press("Enter")
        expect(server).to_be_editable()
        expect(server).to_have_attribute("type", "text")
        expect(server).to_have_attribute("enterkeyhint", "done")
        page.keyboard.press("End")
        page.keyboard.type("/7")
        page.keyboard.press("Enter")
        expect(server).to_be_focused()
        expect(server).not_to_be_editable()
        expect(server).to_have_value("example.test:8080/path/7")
        # Right reaches the button that clears it.
        page.keyboard.press("ArrowRight")
        page.keyboard.press("Enter")
        expect(server).to_be_focused()
        expect(server).to_have_value("")
        expect(buttons.last).to_be_disabled()
        paste(page, "https://   ")
        expect(server).to_have_value("")
        paste(page, "http://https://example.test/live")
        expect(server).to_have_value("example.test/live")
        expect(protocol).to_have_text("http://")
        page.keyboard.press("ArrowLeft")
        page.keyboard.press("Enter")
        expect(protocol).to_have_text("https://")
        password.focus()
        page.keyboard.press("Enter")
        expect(password).to_have_attribute("type", "password")
        # A floating keyboard covers the lower half: the page moves up to show the field.
        page.evaluate("window.__ngInsets({typing:true, keyboard:0, top:0, right:0, bottom:0, left:0})")
        page.wait_for_function("document.activeElement.getBoundingClientRect().bottom <= 282")
        expect(password).to_be_in_viewport(ratio=1)
        page.evaluate("window.__ngInsets({typing:false, keyboard:0, top:0, right:0, bottom:0, left:0})")
        page.wait_for_function("!document.body.style.translate")
        page.keyboard.type("q")
        for key in ["Enter", "ArrowRight", "Enter"]:
            page.keyboard.press(key)
        expect(password).to_have_attribute("type", "text")
        for key in ["ArrowRight", "ArrowRight", "Enter"]:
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
        fresh = page.locator(".side .protocol + input")
        fresh.focus()
        expect(fresh).to_be_focused()
        paste(page, "http://example.test:8080")
        expect(fresh).to_have_value("example.test:8080")
        page.locator(".side form input").nth(2).focus()
        page.keyboard.press("Enter")
        page.keyboard.type("example")
        page.keyboard.press("Enter")
        page.locator(".side form input").last.evaluate("""el => {
            el.value = crypto.randomUUID();
            el.dispatchEvent(new Event('input', {bubbles:true}));
        }""")
        expect(page.locator(".side .connect")).to_be_enabled()
        page.locator(".side .connect").click()
        expect(fresh).to_have_value("")
        expect(page.locator(".side .protocol")).to_have_text("https://")
        assert page.evaluate("window.savedAddress") == "http://example.test:8080"
    page.close()
    print(form, "passed")


def check_protected_fields(browser):
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.route("**/*", serve)
    page.add_init_script(SETUP + """
    localStorage.interface = '"tv"';
    replies.sources_load[0].config.server = 'https://example.test/?q=' + crypto.randomUUID();
    """)
    page.goto("https://app.invalid/")
    page.get_by_role("button", name="Modifier la source").click()
    dialog = page.locator('[role="dialog"]').filter(has=page.locator("fieldset"))
    server = dialog.locator(".protocol + input")
    expect(server).to_have_value("")
    expect(server).to_have_attribute("type", "password")
    dialog.locator(".protocol").click()
    expect(server).to_have_value("")
    server.focus()
    page.keyboard.press("Enter")
    paste(page, "https://example.test/")
    expect(server).to_have_attribute("type", "password")
    expect(server).to_have_value("example.test/")
    page.close()
    print("TV protected fields passed")


with TTFont(next((DIST / "assets").glob("ng-icons-*.woff2"))) as font:
    assert font["glyf"][font.getBestCmap()[0xE70F]].numberOfContours > 0
with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for screen in [("tv", 960, 540), ("desktop", 500, 350), ("phone", 360, 720)]:
        check(browser, *screen)
    check_protected_fields(browser)
    browser.close()
