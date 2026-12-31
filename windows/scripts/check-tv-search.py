"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

READY = SCENE + """
localStorage.interface = '"tv"';
window.requests = 0;
Object.defineProperty(replies, "show_keyboard", { get() { ++window.requests; } });
window.ime = (typing, keyboard = 0) => window.__ngInsets({typing, keyboard, top:0, right:0, bottom:0, left:0});
"""


def search(browser, agent, locale="fr-FR"):
    page = browser.new_page(viewport=dict(width=960, height=540), locale=locale, user_agent=agent)
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(READY + "channels[7].name = 'ข่าวไทย';")
    page.goto("https://app.invalid/")
    page.locator(".rail .item").first.click()
    field = page.locator('[role="search"] input')
    expect(field).to_be_focused()
    expect(field).to_be_editable()
    return page, field, page.locator('[data-hit="0"]')


def on_a_set(browser):
    page, field, first = search(browser, "Android")
    page.wait_for_function("requests === 1")
    page.evaluate("ime(true, 240)")
    # The row of digits: a field that was a password, with its text in the clear.
    expect(field).to_have_attribute("type", "text")
    expect(field).to_have_attribute("enterkeyhint", "search")

    # The keyboard's Search key while the word is still being composed.
    cdp = page.context.new_cdp_session(page)
    cdp.send("Input.imeSetComposition", dict(text="north", selectionStart=5, selectionEnd=5))
    expect(first).to_contain_text("North Coast")
    assert first.bounding_box()["y"] + first.bounding_box()["height"] < 300
    page.evaluate("addEventListener('keydown', e => window.composing ??= e.isComposing, true)")
    page.keyboard.press("Enter")
    assert page.evaluate("composing") is True
    expect(first).to_be_focused()
    page.evaluate("ime(false)")

    # Up reaches the field without the keyboard; OK opens it on the words, to be replaced.
    page.keyboard.press("ArrowUp")
    expect(field).to_be_focused()
    expect(field).not_to_be_editable()
    expect(page.get_by_text("OK : ouvrir le clavier")).to_be_visible()
    assert page.evaluate("requests") == 1
    page.keyboard.press("Enter")
    page.wait_for_function("requests === 2")
    expect(field).to_be_editable()
    page.evaluate("ime(true)")
    page.keyboard.insert_text("city")
    expect(field).to_have_value("city")
    # The keyboard has arrows for the caret: they stay in the field at its ends.
    for key in ["ArrowRight", "ArrowDown", "ArrowRight"]:
        page.keyboard.press(key)
        expect(field).to_be_focused()

    # Hidden keyboard, then another window: what is dictated still arrives.
    page.evaluate("ime(false)")
    expect(field).to_be_editable()
    page.evaluate("""() => {
        const field = document.activeElement;
        for (const type of ['blur', 'focusout', 'focus', 'focusin'])
            field.dispatchEvent(new FocusEvent(type, {bubbles: type.startsWith('focus') && type !== 'focus'}));
    }""")
    expect(field).to_be_editable()
    page.keyboard.insert_text(" lights")
    expect(first).to_contain_text("City Lights")

    # No match: the keyboard closes and the focus stays in the field.
    page.keyboard.insert_text(" zzz")
    expect(page.get_by_text("Aucun résultat.")).to_be_visible()
    page.keyboard.press("Enter")
    expect(field).to_be_focused()
    expect(field).not_to_be_editable()

    # A keyboard plugged into the set types straight in.
    for _ in range(4):
        page.keyboard.press("Backspace")
    expect(first).to_contain_text("City Lights")

    page.keyboard.press("Enter")
    expect(first).to_be_focused()
    page.keyboard.press("Escape")
    expect(field).to_be_focused()
    page.keyboard.press("Escape")
    expect(field).to_have_count(0)
    page.close()


def thai_composition(browser):
    page, field, first = search(browser, "Android", "th-TH")
    page.wait_for_function("requests === 1")
    page.evaluate("ime(true, 240)")
    text = "ข่าว"
    cdp = page.context.new_cdp_session(page)
    cdp.send("Input.imeSetComposition", dict(text=text, selectionStart=len(text), selectionEnd=len(text)))
    expect(field).to_have_value(text)
    expect(first).to_contain_text("ข่าวไทย")
    page.keyboard.press("Enter")
    expect(first).to_be_focused()
    page.evaluate("ime(false)")
    page.keyboard.press("ArrowUp")
    expect(page.get_by_text("OK: เปิดแป้นพิมพ์")).to_be_visible()
    page.close()


def on_a_computer(browser):
    page, field, first = search(browser, "Linux")
    page.keyboard.type("north")
    expect(field).to_have_value("north")
    expect(first).to_contain_text("North Coast")
    page.keyboard.press("Enter")
    expect(first).to_be_focused()
    page.keyboard.press("ArrowUp")
    page.keyboard.press("Backspace")
    expect(field).to_have_value("nort")
    assert page.evaluate("requests") == 0
    page.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    on_a_set(browser)
    thai_composition(browser)
    on_a_computer(browser)
    browser.close()
    print("TV search passed")
