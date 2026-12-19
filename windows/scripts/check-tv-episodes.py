"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

SETUP = SCENE + """
localStorage.interface = '"tv"';
replies.automation.NG_SECTION = 'SERIES';
catalog.series = [{id:'one', name:'Example', group:'Test'}];
replies.episodes = Array.from({length:31}, (_, i) => ({
  id:String(i), season:i < 30 ? 1 : 2, number:i % 30 + 1, title:'Example ' + (i + 1)
}));
"""


def traverse(page, direction, numbers):
    for number in numbers:
        page.keyboard.press(direction)
        assert page.evaluate("""number => {
            const row = document.activeElement;
            const list = row.parentElement.getBoundingClientRect();
            const rect = row.getBoundingClientRect();
            return row.querySelector('.number')?.textContent === String(number)
                && rect.top >= list.top - 1 && rect.bottom <= list.bottom + 1;
        }""", number), number


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.route("**/*", serve)
    page.add_init_script(SETUP)
    page.goto("https://app.invalid/")
    page.locator(".tv-card").first.click()
    summary = page.locator(".episodes .summary")
    expect(summary).to_contain_text("Épisodes 30")
    expect(summary.locator(".down")).to_be_visible()
    expect(summary.locator(".up")).to_have_count(0)
    first = page.locator(".episode").first
    first.focus()
    page.evaluate("""() => {
        for (let i = 0; i < 10; ++i)
            document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {
                key: 'ArrowDown', repeat: i > 0, bubbles: true, cancelable: true
            }));
    }""")
    expect(page.locator(".episode").nth(1)).to_be_focused()
    traverse(page, "ArrowDown", range(3, 31))
    expect(summary.locator(".up")).to_be_visible()
    expect(summary.locator(".down")).to_have_count(0)
    traverse(page, "ArrowDown", [30])
    traverse(page, "ArrowUp", range(29, 0, -1))
    page.keyboard.press("ArrowUp")
    expect(page.locator(".seasons button").first).to_be_focused()
    page.keyboard.press("ArrowRight")
    expect(summary).to_contain_text("Épisodes 1")
    expect(summary.locator(".directions span")).to_have_count(0)
    page.keyboard.press("ArrowDown")
    expect(first).to_be_focused()
    browser.close()
    print("TV season totals, scroll cues and remote navigation passed")
