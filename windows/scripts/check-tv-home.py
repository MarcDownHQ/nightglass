"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

# The backend keeps 90 films and 90 series of three genres, some with a name on two lines. The page gets the first two.
SETUP = SCENE + """
localStorage.interface = '"tv"';
replies.automation.NG_SECTION = 'HOME';
const GENRES = ['action', 'comedy', 'drama'];
const title = (kind) => (_, i) => ({ id: '/' + kind + i, name: kind + ' ' + i + (i % 3 ? '' : ' and the very long name that needs another line'), stream: 'test:',
  poster: null, rating: i % 2 ? 8 : 5, plot: null, added: 1000 + i, genres: [GENRES[i % 3]], group: 'Group ' + i % 4 });
const kept = { movies: Array.from({ length: 90 }, title('Film')), series: Array.from({ length: 90 }, title('Show')) };
const groups = (list) => Object.entries(Object.groupBy(list, (x) => x.group)).map(([g, l]) => [g, l.length]);
Object.assign(catalog, { movies: kept.movies.slice(0, 2), series: kept.series.slice(0, 2), titles: { movies: groups(kept.movies), series: groups(kept.series) } });
localStorage.recents = '["one1","one2","one3"]';
const left = (id) => ({ position: 100, duration: 1000, updated: 1, watched: false, resume: { kind: 'movie', id } });
localStorage.progress = JSON.stringify({ 'one/Film0': left('one/Film0'), 'one/Film1': left('one/Film1') });
const plain = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = async (command, args) => {
  if (command !== 'titles') return plain(command, args);
  const { ids, genre, minimum = 0, order, options, offset = 0, limit = Infinity } = args.query;
  const list = kept[args.kind].filter((x) => (!ids || ids.includes(x.id)) && (!genre || x.genres.includes(genre)) && x.rating >= minimum);
  if (order === 'recent') list.reverse();
  return { count: list.length, options: options ? { genres: GENRES, years: [], countries: [] } : undefined, list: list.slice(offset, offset + limit).map((x) => [0, x]) };
};
"""
ROWS = [
    "Continue watching", "Recent channels", "Movies · Recently added", "Series · Recently added",
    "Movies · New and well rated", "Series · New and well rated",
    "Movies · Action", "Movies · Comedy", "Series · Action", "Movies · Drama", "Series · Comedy", "Series · Drama",
]
AT = "() => document.activeElement.closest('.strip')?.previousElementSibling?.textContent ?? ''"

with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = browser.new_page(viewport=dict(width=960, height=540), locale="en-US", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SETUP)
    page.goto("https://app.invalid/")
    expect(page.locator(".rows h2")).to_have_text(ROWS)

    # What the focus is on takes less than a third of the screen.
    assert page.locator(".stage").bounding_box()["height"] <= 180

    # Down goes one row at a time to the last one, from any card. The row comes to the top, and the next one shows below.
    for column in range(3):
        page.locator(".shortcuts button").first.focus()
        for at, row in enumerate(ROWS):
            page.keyboard.press("ArrowDown")
            page.wait_for_timeout(60)
            assert page.evaluate(AT) == row, (column, row, page.evaluate(AT))
            cards = page.locator(".rows .strip").nth(at + 1).locator("button")
            cards.nth(min(column, cards.count() - 1)).focus()
            if 2 <= at < len(ROWS) - 2:
                page.wait_for_timeout(250)
                below = page.locator(".rows .strip").nth(at + 2).bounding_box()["y"]
                assert below < 460, (row, below)
        page.keyboard.press("ArrowDown")
        assert page.evaluate(AT) == ROWS[-1]
    for row in ROWS[-2::-1]:
        page.keyboard.press("ArrowUp")
        page.wait_for_timeout(60)
        assert page.evaluate(AT) == row, (row, page.evaluate(AT))

    # The latest titles come first, and their row ends on the section.
    fresh = page.locator(".rows .strip").nth(3).locator("button")
    expect(fresh.first).to_have_attribute("aria-label", "Film 89")
    fresh.last.click()
    expect(page.locator(".browse h1, .section h1").first).to_have_text("Movies")
    browser.close()
    print("TV Home rows passed")
