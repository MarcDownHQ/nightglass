"""Run after npm run build with Playwright and Chromium headless shell."""
import sys

from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

# The backend keeps 1,000 films and gives the page two with the catalogue.
TITLES = """
const kept = Array.from({ length: 1000 }, (_, i) => ({ id: "/" + i, name: i === 700 ? "NF - Our House" : "Film " + i,
  group: i % 2 ? "NEW RELEASE" : "NETFLIX", stream: "test:", poster: null, rating: i === 700 ? 9.5 : null, plot: null }));
Object.assign(catalog, { movies: kept.slice(0, 2), titles: { movies: [["NETFLIX", 500], ["NEW RELEASE", 500]], series: [] } });
const plain = window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke = async (command, args) => {
  if (command !== "titles") return plain(command, args);
  const { text = "", group, ids, minimum = 0, offset = 0, limit = Infinity } = args.query;
  const list = args.kind === "movies" ? kept.filter((m) => m.name.toLowerCase().includes(text) && (!group || m.group === group) && (!ids || ids.includes(m.id)) && (m.rating ?? 0) >= minimum) : [];
  return { count: list.length, list: list.slice(offset, offset + limit).map((m) => [0, m]) };
};
"""

with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)

    def opened(form, **size):
        page = browser.new_page(viewport=size, locale="en-US", user_agent="Android")
        page.set_default_timeout(4000)
        page.route("**/*", serve)
        page.add_init_script(SCENE + TITLES + f"localStorage.interface = '\"{form}\"'; replies.automation = {{ NG_SECTION: 'MOVIES' }};")
        page.goto("https://app.invalid/")
        return page

    page = opened("tv", width=960, height=540)
    tabs = page.locator(".browse .tabs")
    wall = page.locator(".browse .wall")
    expect(tabs.locator(".tab").first).to_contain_text("1000")
    expect(wall).to_contain_text("Film 0")
    if len(sys.argv) > 1:
        page.screenshot(path=f"{sys.argv[1]}/tv-movies.png")
    # Down from poster to poster, past the first pages of titles.
    wall.locator("button").first.focus()
    for row in range(1, 90):
        page.keyboard.press("ArrowDown")
        expect(wall.locator(".cell", has_text=f"Film {row * 5}").locator("button")).to_be_focused()
    tabs.locator(".tab", has_text="RELEASE").click()
    expect(wall).to_contain_text("Film 1")
    expect(wall).not_to_contain_text("Film 0")
    page.locator(".rail .item").first.click()
    page.locator('[role="search"] input').fill("our house")
    hit = page.locator('[data-hit="0"]')
    expect(hit).to_contain_text("NF - Our House")
    if len(sys.argv) > 1:
        page.screenshot(path=f"{sys.argv[1]}/tv-search.png")
    hit.click()
    expect(page.locator("h1", has_text="Our House")).to_be_visible()
    page.close()

    page = opened("phone", width=411, height=914)
    expect(page.locator("body")).to_contain_text("1,000 titles")
    page.locator(".grid .viewport").hover()
    for _ in range(80):
        page.mouse.wheel(0, 1500)
        page.wait_for_timeout(20)
    expect(page.locator(".grid")).to_contain_text("Film 999")
    if len(sys.argv) > 1:
        page.screenshot(path=f"{sys.argv[1]}/phone-movies.png")
    browser.close()
    print("Paged titles passed")
