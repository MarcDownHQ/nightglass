"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

# The backend keeps 30 films in Drama, 3 in Short and 1 in each of 40 more categories, and 25 series. The page gets the
# first two of each with the catalogue. The others take a moment to come.
SETUP = SCENE + """
localStorage.interface = '"tv"';
const title = (kind) => (_, i) => ({ id: '/' + kind + i, name: kind + ' ' + i, stream: 'test:', poster: null, rating: null, plot: null, added: 1000 + i,
  group: kind === 'Show' ? 'Sagas' : i < 30 ? 'Drama' : i < 33 ? 'Short' : 'Group ' + i });
const kept = { movies: Array.from({ length: 73 }, title('Film')), series: Array.from({ length: 25 }, title('Show')) };
const groups = (list) => Object.entries(Object.groupBy(list, (x) => x.group)).map(([g, l]) => [g, l.length]);
Object.assign(catalog, { movies: kept.movies.slice(0, 2), series: kept.series.slice(0, 2), titles: { movies: groups(kept.movies), series: groups(kept.series) } });
window.infos = [];
const info = (id) => { infos.push(id); return { plot: 'About ' + id, cast: null, director: null, genre: 'Heist', release: '1999-01-01', duration: '90', rating: null, trailer: null, backdrop: null }; };
const plain = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = async (command, args) => {
  if (command === 'movie_info') return info(args.movie.id);
  if (command === 'series_info') return info(args.series.id);
  if (command !== 'titles') return plain(command, args);
  await new Promise((done) => setTimeout(done, 250));
  const { group, ids, order, offset = 0, limit = Infinity } = args.query;
  if (args.query.minimum) return { count: 0, list: [] };
  const list = kept[args.kind].filter((x) => (!group || x.group === group) && (!ids || ids.includes(x.id)));
  if (order === 'recent') list.reverse();
  return { count: list.length, list: list.slice(offset, offset + limit).map((x) => [0, x]) };
};
"""


def opened(browser, section):
    page = browser.new_page(viewport=dict(width=960, height=540), locale="en-US", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SETUP + f"replies.automation.NG_SECTION = '{section}';")
    page.goto("https://app.invalid/")
    return page


def press(page, *keys):
    for key in keys:
        page.keyboard.press(key)
        page.wait_for_timeout(120)


def menu(page, label):
    page.keyboard.down("Enter")
    page.wait_for_timeout(700)
    page.keyboard.up("Enter")
    page.get_by_role("menuitem", name=label).click()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = opened(browser, "MOVIES")
    title = page.locator(".stage h1")
    theme = page.locator(".themes [aria-current]")
    card = page.locator(".rows .tv-card:focus")

    # The grid stays the default. The button beside Search turns it into rows.
    expect(page.locator(".wall .tv-card").first).to_be_visible()
    page.get_by_role("button", name="Show as rows").focus()
    press(page, "Enter")
    expect(theme).to_have_text("Recently added")
    expect(title).to_have_text("Film 72")

    # The focus goes down before the titles of a row come, and stays where it is when they do.
    press(page, *["ArrowRight"] * 2)
    page.evaluate("infos.length = 0")
    press(page, "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown")
    expect(theme).to_have_text("Group 36")
    expect(title).to_have_text("Film 36")
    expect(card).to_have_attribute("aria-label", "Film 36")
    gap = page.evaluate("""() => document.activeElement.closest('.row').getBoundingClientRect().top - document.querySelector('.rows').getBoundingClientRect().top""")
    assert abs(gap) <= 2, gap

    # Only the film the focus rests on is asked about.
    expect(page.locator(".stage")).to_contain_text("About /Film36")
    expect(page.locator(".stage")).to_contain_text("1999 · 1 h 30 min · Heist")
    assert page.evaluate("infos") == ["/Film36"], page.evaluate("infos")

    # "See all" opens the grid on its first poster. Back returns there.
    page.locator(".themes").get_by_text("Drama").click()
    expect(title).to_have_text("Film 0")
    expect(page.locator("[data-group='cat:Drama'] .tv-card")).to_have_count(20)
    page.locator("[data-group='cat:Drama'] .all").focus()
    press(page, "Enter")
    expect(page.locator(".wall .tv-card").first).to_be_focused()
    expect(page.locator(".tab[aria-current]")).to_contain_text("Drama")
    page.keyboard.press("Escape")
    expect(page.locator(".all:focus")).to_have_text("See all30")

    # So does a row of the latest, whose grid has them in that order. The next grid is on everything again.
    page.locator("[data-group='recent'] .all").focus()
    press(page, "Enter")
    expect(page.locator(".wall .tv-card b").first).to_have_text("Film 72")
    page.keyboard.press("Escape")
    expect(page.locator(".all:focus")).to_have_text("See all73")
    page.locator(".themes").get_by_text("Drama").click()

    # Back from a film returns to its poster.
    page.locator("[data-group='cat:Drama'] .tv-card").nth(3).focus()
    press(page, "Enter")
    expect(page.locator("[data-layer] h1")).to_have_text("Film 3")
    page.keyboard.press("Escape")
    expect(card).to_have_attribute("aria-label", "Film 3")

    # A film added to My list opens a row above, and the focus stays on it. Removed from there, it leaves the focus in the rows.
    menu(page, "Add to My list")
    expect(page.locator(".themes")).to_contain_text("My list")
    expect(card).to_have_attribute("aria-label", "Film 3")
    expect(card).to_be_in_viewport(ratio=1)
    page.locator(".themes").get_by_text("My list").click()
    expect(card).to_have_attribute("aria-label", "Film 3")
    menu(page, "Remove from My list")
    expect(page.locator(".themes")).not_to_contain_text("My list")
    expect(card).to_have_count(1)

    # The choice survives a restart, and the grid comes back with the focus on a poster.
    page.reload()
    expect(card).to_have_attribute("aria-label", "Film 72")
    page.get_by_role("button", name="Show as a grid").focus()
    press(page, "Enter")
    expect(page.locator(".wall .tv-card").first).to_be_focused()
    page.close()

    # Series share the choice and the rows.
    page = opened(browser, "SERIES")
    page.get_by_role("button", name="Show as rows").focus()
    press(page, "Enter")
    title = page.locator(".stage h1")
    expect(title).to_have_text("Show 24")
    expect(page.locator(".stage")).to_contain_text("About /Show24")
    press(page, "ArrowDown", "ArrowRight")
    expect(title).to_have_text("Show 1")
    press(page, "Enter")
    expect(page.locator("[data-layer] h1")).to_have_text("Show 1")
    browser.close()
    print("TV title rows passed")
