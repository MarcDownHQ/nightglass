"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SCENE + """localStorage.interface = '"tv"';""")
    page.goto("https://app.invalid/")
    page.locator(".rail .item").first.click()
    entry = page.locator('[role="search"] .entry')
    expect(entry.locator("[data-focus-default]")).to_be_focused()
    for direction, text in [("Left", "f"), ("Right", "a"), ("Right", "b"), ("Up", None), ("Up", "Espace"), ("Down", None), ("Down", "b")]:
        page.keyboard.press("Arrow" + direction)
        if text is None:
            expect(entry.locator("input")).to_be_focused()
            continue
        expect(entry.locator("button:focus")).to_have_text(text)
    page.keyboard.type("North")
    first = page.locator('[data-hit="0"]')
    expect(first).to_contain_text("North Coast")
    page.keyboard.press("ArrowUp")
    field = entry.locator("input")
    expect(field).to_be_focused()
    expect(field).not_to_be_editable()
    page.keyboard.press("Enter")
    expect(field).to_be_editable()
    for _ in range(2):
        page.keyboard.press("ArrowLeft")
    page.keyboard.press("Backspace")
    expect(field).to_have_value("Noth")
    page.keyboard.type("r")
    expect(field).to_have_value("North")
    page.keyboard.press("Enter")
    expect(first).to_be_focused()
    page.keyboard.press("ArrowLeft")
    field.focus()
    page.keyboard.press("ArrowUp")
    expect(entry.locator("button:focus")).to_contain_text("Résultats")
    page.keyboard.press("Enter")
    expect(first).to_be_focused()
    page.keyboard.press("ArrowLeft")
    expect(entry.locator("button:focus")).to_be_in_viewport(ratio=1)
    page.keyboard.press("Escape")
    expect(entry).to_have_count(0)
    browser.close()
    print("TV search passed")
