"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

DUE = """
replies.device_form = 'phone';
const now = Math.floor(Date.now() / 1000);
localStorage.reminders = JSON.stringify(['News', 'Weather'].map((title, i) => (
  { channel: `gone${i}`, channelName: 'North', title, start: now - 60, end: now + 3600 })));
"""
PICTURE = "https://images.invalid/coast.svg"
LOGO = '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>'
COVERED = """() => {
    const box = document.querySelector('.banner').getBoundingClientRect();
    return [...document.querySelectorAll('button, input')]
        .filter(node => !node.closest('.banners, [inert]') && node.checkVisibility({ visibilityProperty: true }))
        .filter(node => {
            const { top, right, bottom, left, height } = node.getBoundingClientRect();
            return height && right > box.left && left < box.right && bottom > box.top && top < box.bottom - 0.5;
        }).map(node => node.ariaLabel || node.innerText);
}"""


def pictures(browser):
    page = browser.new_page(viewport=dict(width=411, height=914), user_agent="Android", has_touch=True)
    page.set_default_timeout(4000)
    down = [True]
    page.route("**/*", lambda route: route.fulfill(content_type="image/svg+xml", body=LOGO)
               if route.request.url == PICTURE and not down[0] else serve(route))
    page.add_init_script("localStorage.interface = '\"phone\"';" + SCENE + "replies.device_form = 'phone';")
    page.goto("https://app.invalid/")
    page.locator("nav button").nth(1).tap()
    row = page.locator(".screen:not(.off) .main.ph-row", has_text="North Coast")
    expect(row.locator(".logo span")).to_be_visible()
    down[0] = False
    page.evaluate("dispatchEvent(new Event('online'))")
    expect(row.locator(".logo img")).to_be_visible()
    page.close()


def check(browser, width, height):
    page = browser.new_page(viewport=dict(width=width, height=height), user_agent="Android", has_touch=True, reduced_motion="reduce")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script("localStorage.interface = '\"phone\"';" + SCENE + DUE)
    page.goto("https://app.invalid/")
    assert page.evaluate("document.documentElement.lang") == "en"
    banner = page.locator(".banner").locator("visible=true")

    def free():
        expect(banner).to_have_count(1)
        assert page.evaluate(COVERED) == [], (width, height)

    free()
    page.get_by_role("button", name="Search", exact=True).first.tap()
    expect(page.locator(".page input")).to_be_visible()
    free()
    page.get_by_role("button", name="Back", exact=True).tap()
    expect(page.locator(".page")).to_have_count(0)
    page.set_viewport_size(dict(width=height, height=width))
    page.locator("nav button").nth(1).tap()
    free()
    banner.get_by_role("button", name="Dismiss").tap()
    expect(banner).to_contain_text("Weather")
    free()
    banner.get_by_role("button", name="Dismiss").tap()
    expect(banner).to_have_count(0)
    assert page.evaluate("document.documentElement.style.getPropertyValue('--reminder-room')") == ""
    page.close()


MINI = """
replies.device_form = 'phone';
window.asked = [];
const { invoke } = window.__TAURI_INTERNALS__;
window.__TAURI_INTERNALS__.invoke = (command, args) => { window.asked.push(command); if (command === 'video_place') window.placed = args.rect; return invoke(command, args); };
"""


def mini_player(browser, motion):
    page = browser.new_page(viewport=dict(width=411, height=914), user_agent="Android", has_touch=True, reduced_motion=motion)
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script("localStorage.interface = '\"phone\"';" + SCENE + MINI)
    page.goto("https://app.invalid/")
    page.locator("nav button").nth(1).tap()
    page.locator(".screen:not(.off) .main.ph-row", has_text="City Lights").tap()
    watch = page.locator(".watch")
    expect(watch).to_be_visible()
    for over in ["Search", "Settings"]:
        page.get_by_role("button", name="Minimize the player").tap()
        expect(watch).not_to_be_visible()
        if over == "Settings":
            page.get_by_role("button", name="More", exact=True).first.tap()
        page.get_by_role("button", name=over).first.tap()
        expect(page.locator(".page")).to_be_visible()
        tunes = page.evaluate("window.asked.filter(command => command === 'mpv_play').length")
        page.get_by_role("button", name="Open the player").locator("visible=true").tap()
        expect(page.locator(".page")).to_have_count(0)
        expect(watch).to_be_visible()
        expect(watch.locator("h1")).to_have_text("City Lights")
        assert page.evaluate("window.asked.filter(command => command === 'mpv_play').length") == tunes == 1

    page.get_by_role("button", name="Minimize the player").tap()
    for width, height in [(411, 914), (914, 411)]:
        page.set_viewport_size(dict(width=width, height=height))
        for keyboard in [220, 0]:
            page.evaluate("keyboard => window.__ngInsets({ top: 24, right: 0, bottom: 24, left: 0, keyboard })", keyboard)
            end = f"=== {height - keyboard}" if keyboard else f"< {height - 24}"
            page.wait_for_function(f"document.querySelector('.screens').getBoundingClientRect().bottom {end}")

    # iOS can tell the page its old height as the phone turns, and nothing after.
    page.evaluate("Object.defineProperty(window, 'innerHeight', { configurable: true, get: () => 411 })")
    page.set_viewport_size(dict(width=411, height=914))
    page.wait_for_function("document.querySelector('.backdrop').style.clipPath.includes('M 0 0 H 411 V 914 H 0 Z')")
    page.evaluate("delete window.innerHeight")

    page.get_by_role("button", name="Open the player").locator("visible=true").tap()
    page.get_by_role("button", name="Full screen").tap()
    # A turning phone can get its new height last: the picture then moves and keeps its size.
    page.set_viewport_size(dict(width=800, height=900))
    for height in [900, 500]:
        page.evaluate("height => { document.querySelector('div.full').style.cssText = `bottom: auto; height: ${height}px`; }", height)
        page.wait_for_timeout(300)
        place = page.evaluate("(() => { const r = document.querySelector('div.full .video').getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(v => Math.round(v * devicePixelRatio)); })()")
        assert page.evaluate("window.placed") == place, (height, page.evaluate("window.placed"), place)
    page.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for size in [(411, 914), (320, 568)]:
        check(browser, *size)
    pictures(browser)
    for motion in ["reduce", "no-preference"]:
        mini_player(browser, motion)
    browser.close()

print("Phone reminder, mini player and keyboard passed")
