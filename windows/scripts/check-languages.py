"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import ROOT, SCENE, serve

FORMS = {"desktop": (760, 500), "phone": (360, 640), "tv": (960, 540)}


def home(browser, form, scene=""):
    width, height = FORMS[form]
    page = browser.new_page(viewport=dict(width=width, height=height), locale="th-TH",
                            user_agent="Linux" if form == "desktop" else "Android", reduced_motion="reduce")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SCENE + f"""
        localStorage.interface = '"{form}"';
        replies.device.tv = '{form}' === 'tv';
        replies.automation.NG_SECTION = 'HOME';
        replies.recordings = [];
        replies['plugin:app|version'] = '1.2.3';
    """ + scene)
    page.goto("https://app.invalid/")
    expect(page.locator("html")).to_have_attribute("lang", "th")
    return page


def settings(browser, form):
    page = home(browser, form)
    if form == "phone":
        page.get_by_role("button", name="เพิ่มเติม", exact=True).click()
    page.get_by_role("button", name="การตั้งค่า").first.click()
    label = page.get_by_text("ภาษา", exact=True)
    expect(label).to_be_visible()
    check_labels(page)
    if form == "desktop":
        select = page.locator("select").filter(has=page.locator('option[value="th"]'))
        expect(select).to_have_value("auto")
        select.select_option("en")
    elif form == "phone":
        page.get_by_text("ตามอุปกรณ์", exact=True).click()
        page.get_by_text("English", exact=True).click()
    else:
        row = page.locator(".settings button").filter(has=label)
        expect(page.locator(".settings button:focus")).to_be_visible()
        for _ in range(page.locator(".settings button").count()):
            if row.evaluate("el => el === document.activeElement"):
                break
            page.keyboard.press("ArrowDown")
        expect(row).to_be_focused()
        page.keyboard.press("Enter")
    expect(page.locator("html")).to_have_attribute("lang", "en")
    expect(page.get_by_text("Language", exact=True)).to_be_visible()
    assert page.evaluate("JSON.parse(localStorage.language)") == "en"
    return page


def check_labels(page, expand=False):
    labels = page.locator(".settings h3, .settings .text b, section h2, .segments button")
    assert labels.count() > 0
    page.evaluate("document.fonts.ready")
    clipped = labels.evaluate_all("""(labels, expand) => {
        if (expand) for (const el of labels) {
            const text = el.textContent;
            el.textContent = '［' + text.replace(/[aeiou]/gi, '$&́$&') + '］';
        }
        return labels.filter(el => {
            const box = el.closest('.text') || el;
            const range = document.createRange();
            range.selectNodeContents(el);
            const bounds = box.getBoundingClientRect();
            return Array.from(range.getClientRects()).some(r =>
                r.left < bounds.left - 1 || r.right > bounds.right + 1 ||
                r.left < 0 || r.right > innerWidth + 1);
        }).map(el => el.textContent);
    }""", expand)
    assert not clipped, clipped


def content_layout(browser, form):
    page = home(browser, form, """
        const now = Math.floor(Date.now() / 1000);
        const title = 'พื้นที่น้ำท่วม เรื่องนี้ที่ทุกคนต้องรู้ การเดินทางของผู้ซื้อ '.repeat(3);
        catalog.movies = [{id:'m1', name:title, group:'Cinema', stream:'test:'}];
        for (const channel of channels) channel.group = 'Local news and entertainment '.repeat(3);
        channels[0].epgId = 'one';
        channels[0].stream = 'test:';
        catalog.programmes = [0, 1].map(i => ({
            channel:'one', title, desc:'รายละเอียดของรายการ '.repeat(20),
            start:now-1200+i*3600, end:now+2400+i*3600
        }));
    """)
    selector = {"desktop": ".poster .caption b", "phone": ".show b", "tv": ".stage h1"}[form]
    title = page.locator(selector).first
    expect(title).to_contain_text("พื้นที่น้ำท่วม")
    page.evaluate("document.fonts.ready")
    height, natural = title.evaluate("""el => {
        const height = el.getBoundingClientRect().height;
        el.style.lineHeight = 'normal';
        el.style.height = 'auto';
        const natural = el.getBoundingClientRect().height;
        el.style.removeProperty('height');
        el.style.removeProperty('line-height');
        return [height, natural];
    }""")
    assert height >= natural - 1, (form, height, natural)
    if form == "tv":
        upcoming = page.locator(".stage .next")
        expect(upcoming).to_be_visible()
        assert upcoming.evaluate("""el => el.scrollHeight <= el.clientHeight + 1 &&
            el.getBoundingClientRect().bottom <= el.closest('.stage').getBoundingClientRect().bottom + 1""")
    if form == "desktop":
        page.set_viewport_size(dict(width=1024, height=640))
        page.evaluate("localStorage.language = JSON.stringify('fr')")
        page.reload()
        page.get_by_role("button", name="Direct", exact=True).first.click()
        caption = page.locator(".pick .caption")
        expect(caption).to_have_text("Toutes les chaînes")
        assert caption.evaluate("el => el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1")
    if form == "phone":
        title.click()
        page.set_viewport_size(dict(width=568, height=320))
        schedule = page.locator(".watch .tabs button").last
        expect(schedule).to_be_visible()
        assert schedule.evaluate("el => el.scrollWidth <= el.clientWidth + 1")
        tabs = page.locator(".watch .tabs")
        assert tabs.evaluate("""el => {
            const next = el.children[1].getBoundingClientRect();
            return next.left + 32 <= el.getBoundingClientRect().right;
        }""")
        page.locator(".watch .over.full").click()
        page.set_viewport_size(dict(width=320, height=568))
        controls = page.locator(".centre button")
        expect(controls).to_have_count(5)
        assert controls.evaluate_all("""buttons => buttons.every(button => {
            const rect = button.getBoundingClientRect();
            return rect.width >= 44 && rect.left >= 0 && rect.right <= innerWidth;
        })""")
    page.close()


def device_language(browser):
    page = browser.new_page(locale="th-TH")
    page.route("**/*", serve)
    page.add_init_script(SCENE + """delete Object.hasOwn; localStorage.language = '"unknown"';""")
    page.goto("https://app.invalid/")
    expect(page.locator("html")).to_have_attribute("lang", "th")
    page.evaluate("""() => {
        Object.defineProperty(navigator, "language", {value: "fr-CA"});
        dispatchEvent(new Event("languagechange"));
    }""")
    expect(page.locator("html")).to_have_attribute("lang", "fr")
    expect(page.get_by_role("button", name="Réglages").first).to_be_visible()
    page.close()


def expiry(browser):
    page = browser.new_page(locale="en-US", user_agent="Linux")
    page.route("**/*", serve)
    page.add_init_script(SCENE + """
        replies.automation.NG_SECTION = 'SOURCES';
        catalog.account = {expires: Math.floor(Date.now() / 1000) - 60};
    """)
    page.goto("https://app.invalid/")
    expect(page.locator(".account")).to_contain_text("Expired on")
    page.close()


def transfer(browser):
    for locale, title in [("en-US", "Send a plugin"), ("fr-FR", "Envoyer un plugin"), ("th-TH", "ส่งปลั๊กอิน")]:
        page = browser.new_page(locale=locale)
        page.set_content((ROOT / "src-tauri/src/send-plugin.html").read_text(encoding="utf-8"))
        expect(page.locator("h1")).to_have_text(title)
        expect(page.locator("html")).to_have_attribute("lang", locale[:2])
        page.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    for form in FORMS:
        content_layout(browser, form)
        page = settings(browser, form)
        if form == "phone":
            page.set_viewport_size(dict(width=320, height=568))
        check_labels(page, expand=True)
        page.reload()
        if form == "phone":
            page.get_by_role("button", name="More", exact=True).click()
        expect(page.get_by_role("button", name="Settings").first).to_be_visible()
        expect(page.locator("html")).to_have_attribute("lang", "en")
        page.close()
        print(form, "language and expanded labels passed")
    device_language(browser)
    expiry(browser)
    transfer(browser)
    browser.close()
