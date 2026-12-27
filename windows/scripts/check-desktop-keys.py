"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

HOSTING = """
const hour = 3600, now = Math.floor(Date.now() / 1000 / hour) * hour;
const lineup = Array.from({ length: 20 }, (_, i) => ({ ...channels[0], id: `c${i}`, name: `North ${i}`, number: i + 1, epgId: `c${i}` }));
const movie = { id: 'm1', name: 'The Cartographer', group: null, poster: null, stream: 'https://media.invalid/m1.mp4', rating: null, plot: null };
replies.catalog = replies.catalog_cached = { ...catalog, channels: lineup, movies: [movie] };
replies.guide = replies.guide_cached = Object.fromEntries(lineup.map(({ id }) => [id,
  Array.from({ length: 8 }, (_, i) => ({ channel: id, start: now + (i - 3) * hour, end: now + (i - 2) * hour, title: `Program ${i}`, desc: 'About it.' }))]));
replies.movie_url = movie.stream;
replies.automation.NG_SECTION = 'GUIDE';
replies.sync_status = {role:'host', state:'hosting', code:'1234567 example', followers:0, uploads:[], reason:null, restreamed:[], host:null};
"""
STOPPED = "window.sent.includes('sync_stop')"
COUNT = """
window.sent = [];
const invoke = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = (command, args) => { window.sent.push(command); return invoke(command, args); };
"""


def in_view(page):
    return page.locator(".programme.on").evaluate("""node => {
        const row = node.getBoundingClientRect(), view = node.closest('.viewport').getBoundingClientRect();
        return row.top >= view.top - 1 && row.bottom <= view.bottom + 1;
    }""")


def opened(browser, width, height):
    page = browser.new_page(viewport=dict(width=width, height=height), user_agent="Linux", reduced_motion="reduce")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script("localStorage.interface = '\"desktop\"';" + SCENE + HOSTING + COUNT)
    page.goto("https://app.invalid/")
    expect(page.locator(".programme").first).to_be_visible()
    return page


def search_keeps_its_keys(browser):
    page = opened(browser, 1280, 800)
    palette = page.locator(".palette")
    expect(page.locator(".card.bar")).to_be_visible()
    page.keyboard.press("Control+k")
    page.keyboard.type("North")
    expect(palette.locator("li button").first).to_be_visible()
    for key in ["Shift+Tab", "Tab", "Tab"]:
        page.keyboard.press(key)
        assert palette.evaluate("node => node.contains(document.activeElement)"), key
    page.keyboard.press("Escape")
    expect(palette).to_have_count(0)
    page.keyboard.press("F1")
    expect(page.get_by_role("dialog")).to_be_visible()
    for key in ["y", "Control+k", "Control+1", "ArrowDown"]:
        page.keyboard.press(key)
    expect(palette).to_have_count(0)
    page.keyboard.press("Enter")
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(page.locator(".details")).to_have_count(0)
    expect(page.locator(".guide")).to_be_visible()
    assert not page.evaluate(STOPPED)
    page.keyboard.press("y")
    assert page.evaluate(STOPPED)
    page.close()


def the_selection_stays_in_view(browser):
    page = opened(browser, 960, 600)
    for _ in range(9):
        page.keyboard.press("ArrowDown")
    page.wait_for_timeout(200)
    assert in_view(page)
    for size in [(960, 500), (760, 460), (506, 333), (380, 250)]:
        page.set_viewport_size(dict(width=size[0], height=size[1]))
        page.wait_for_timeout(200)
        assert in_view(page), size
    expect(page.locator(".pill.bar")).to_be_visible()
    page.close()


def a_list_scrolled_away_stays(browser):
    page = opened(browser, 960, 450)
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowDown")
    view = page.locator(".guide .viewport")
    view.evaluate("node => { node.scrollTop = 700; }")
    page.wait_for_timeout(100)
    page.set_viewport_size(dict(width=960, height=425))
    page.wait_for_timeout(300)
    assert view.evaluate("node => node.scrollTop") > 600
    page.close()


def tab_leaves_the_menu_not_for_the_page(browser):
    page = opened(browser, 1280, 800)
    for key in ["Shift+Tab", "Tab", "Escape"]:
        page.locator(".programme", has_text="Program 4").first.click(button="right")
        expect(page.get_by_role("menu")).to_be_visible()
        page.keyboard.press(key)
        expect(page.get_by_role("menu")).to_have_count(0)
        page.keyboard.press("Enter")
        assert not page.evaluate(STOPPED), key
    page.close()


def escape_closes_the_top_one_first(browser):
    page = opened(browser, 960, 600)
    page.keyboard.press("Control+2")
    categories = page.locator(".popover")
    page.keyboard.press("t")
    expect(categories).to_be_visible()
    for key, above in [("Control+k", ".palette"), ("F1", "[role=dialog]")]:
        page.keyboard.press(key)
        expect(page.locator(above).last).to_be_visible()
        page.keyboard.press("Escape")
        expect(page.locator(above)).to_have_count(0)
        expect(categories).to_be_visible()
    page.keyboard.press("Escape")
    expect(categories).to_have_count(0)
    page.close()


def the_categories_keep_their_keys(browser):
    page = opened(browser, 960, 600)
    page.keyboard.press("Control+2")
    categories = page.locator(".popover")
    page.keyboard.press("t")
    expect(categories).to_be_visible()
    page.keyboard.press("Tab")
    page.evaluate("window.sent.length = 0")
    for key in ["ArrowDown", "ArrowDown", "ArrowUp"]:
        page.keyboard.press(key)
        assert categories.evaluate("node => node.contains(document.activeElement)"), key
    page.wait_for_timeout(300)
    assert not page.evaluate("window.sent.some(command => /play|loadfile|mpv_command/.test(command))")
    page.keyboard.press("t")
    expect(categories).to_have_count(0)
    page.keyboard.press("t")
    categories.locator("input").fill("zzz")
    page.keyboard.press("Tab")
    expect(categories).to_have_count(0)
    page.evaluate("document.activeElement.blur()")
    page.keyboard.press("t")
    expect(categories).to_be_visible()
    page.keyboard.press("Control+k")
    page.keyboard.type("Cartographer")
    expect(page.locator(".palette li button").first).to_contain_text("The Cartographer")
    page.keyboard.press("Enter")
    expect(page.locator(".hud")).to_be_visible()
    expect(categories).to_have_count(0)
    page.keyboard.press("Escape")
    expect(page.locator(".hud")).to_have_count(0)
    page.close()


def paging_takes_the_selection_along(browser):
    page = opened(browser, 960, 600)
    hours = page.locator(".times .mono").first
    chosen = page.locator(".programme.on")

    def press(*keys):
        for key in keys:
            page.keyboard.press(key)
        page.wait_for_timeout(200)
        assert in_view(page)
        assert chosen.evaluate("node => node.innerText.includes(document.querySelector('.details h2').innerText)")
        assert chosen.evaluate("""node => {
            const box = node.getBoundingClientRect(), track = node.closest('.track').getBoundingClientRect();
            return box.right > track.left && box.left < track.right;
        }""")
        return hours.inner_text()

    now = press("ArrowDown", "ArrowDown")
    later = press("PageDown", "PageDown")
    assert later != now
    assert press("ArrowDown") == later
    earlier = press("PageUp", "PageUp", "PageUp")
    assert press("ArrowUp") == earlier
    assert press("Home") == now
    page.keyboard.press("Escape")
    expect(chosen).to_have_count(0)
    page.keyboard.press("PageDown")
    page.keyboard.press("PageDown")
    expect(hours).to_have_text(later)
    assert press("ArrowDown") == later
    page.close()


def a_click_keeps_its_place(browser):
    page = opened(browser, 1280, 800)
    chosen = page.locator(".programme.on")
    details = page.locator(".details")

    def click(title):
        page.locator(".programme", has_text=title).nth(2).click()
        expect(details).to_contain_text("North 2")
        expect(details).to_contain_text(title)

    click("Program 3")
    page.keyboard.press("PageDown")
    page.keyboard.press("PageDown")
    expect(details).to_contain_text("North 2")
    expect(details).not_to_contain_text("Program 3")
    assert in_view(page)
    page.get_by_role("button", name="Now", exact=True).click()
    expect(details).to_contain_text("Program 3")
    page.keyboard.press("Escape")
    for _ in range(3):
        page.keyboard.press("PageUp")
    click("Program 1")
    page.keyboard.press("Enter")
    page.wait_for_timeout(200)
    expect(chosen).to_have_count(1)
    assert not page.evaluate("window.sent.some(command => command.includes('play'))")
    page.get_by_role("button", name="Favorites only").click()
    expect(details).to_have_count(0)
    page.keyboard.press("Enter")
    expect(page.locator(".guide")).to_be_visible()
    page.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    search_keeps_its_keys(browser)
    the_selection_stays_in_view(browser)
    a_list_scrolled_away_stays(browser)
    tab_leaves_the_menu_not_for_the_page(browser)
    escape_closes_the_top_one_first(browser)
    the_categories_keep_their_keys(browser)
    paging_takes_the_selection_along(browser)
    a_click_keeps_its_place(browser)
    browser.close()
    print("Desktop keys passed")
