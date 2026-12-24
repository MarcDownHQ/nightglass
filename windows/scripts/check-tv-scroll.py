"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

SETUP = SCENE + """
localStorage.interface = '"tv"';
catalog.movies = Array.from({length:600}, (_, i) => ({
  id:'m' + i, name:'Movie ' + i, group:'Group ' + (i % 60), poster:null, stream:'', headers:{}
}));
catalog.series = [{id:'one', name:'Example', group:'Test'}];
replies.episodes = Array.from({length:40}, (_, i) => ({
  id:String(i), season:Math.floor(i / 2) + 1, number:i % 2 + 1, title:'Episode ' + (i + 1)
}));
"""

HOLD = """([key, count, every, repeat]) => new Promise((done) => {
    const seen = [];
    const step = (i) => {
        if (i === count) return done(seen);
        document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {
            key, repeat: repeat && i > 0, bubbles: true, cancelable: true
        }));
        setTimeout(() => {
            const row = document.activeElement;
            const list = row.closest('.viewport, .scroll')?.getBoundingClientRect();
            const box = row.getBoundingClientRect();
            seen.push([row.querySelector('b, .name')?.textContent ?? row.textContent.trim(),
                !!list && box.top >= list.top - 1 && box.bottom <= list.bottom + 1]);
            step(i + 1);
        }, every);
    };
    step(0);
})"""


def open_section(browser, section):
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SETUP + f"replies.automation.NG_SECTION = '{section}';")
    page.goto("https://app.invalid/")
    page.locator(".tv-card").first.wait_for()
    return page


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = open_section(browser, "MOVIES")

    # A remote that sends a held arrow as separate presses: each one moves a row, always in view.
    page.locator(".wall .tv-card").nth(2).focus()
    assert page.evaluate(HOLD, ["ArrowDown", 40, 40, False]) == [[f"Movie {2 + 5 * i}", True] for i in range(1, 41)]
    assert page.evaluate(HOLD, ["ArrowUp", 40, 40, False]) == [[f"Movie {202 - 5 * i}", True] for i in range(1, 41)]

    # A repeating key: slower than it repeats, a row at a time, always in view.
    seen = page.evaluate(HOLD, ["ArrowDown", 40, 40, True])
    rows = list(dict.fromkeys(name for name, _ in seen))
    assert all(shown for _, shown in seen), seen
    assert rows == [f"Movie {7 + 5 * i}" for i in range(len(rows))], rows
    assert 8 <= len(rows) <= 16, rows

    # Passing categories opens none of them, only the one the focus rests on or leaves for the wall.
    tabs = page.locator(".tabs .tab")
    title = page.locator(".wall .tv-card b").first
    tabs.first.focus()
    page.wait_for_timeout(500)
    page.evaluate("""() => {
        window.opened = [];
        new MutationObserver(() => opened.push(document.querySelector('.tab[aria-current]')?.textContent))
            .observe(document.querySelector('.tabs'), {attributeFilter: ['aria-current'], subtree: true});
    }""")
    page.evaluate(HOLD, ["ArrowDown", 12, 40, False])
    expect(tabs.nth(12)).to_be_focused()
    expect(tabs.nth(12)).to_have_attribute("aria-current", "true")
    expect(title).to_have_text("Movie 10")
    assert len(page.evaluate("opened")) <= 2, page.evaluate("opened")
    page.evaluate(HOLD, ["ArrowDown", 5, 40, False])
    page.keyboard.press("ArrowRight")
    expect(title).to_have_text("Movie 15")
    expect(page.locator(".wall .tv-card:focus")).to_have_count(1)
    page.close()

    page = open_section(browser, "SERIES")
    page.locator(".tv-card").first.click()
    seasons = page.locator(".seasons button")
    seasons.first.focus()
    page.wait_for_timeout(500)
    page.evaluate(HOLD, ["ArrowRight", 6, 40, False])
    page.keyboard.press("ArrowDown")
    expect(page.locator(".episode").first).to_be_focused()
    expect(page.locator(".episode b").first).to_have_text("Episode 13")
    browser.close()
    print("TV held arrows passed")
