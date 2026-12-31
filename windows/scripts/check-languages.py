"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import ROOT, SCENE, serve

FORMS = {"desktop": (760, 500), "phone": (360, 640), "tv": (960, 540)}


def settings(browser, form):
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
    """)
    page.goto("https://app.invalid/")
    expect(page.locator("html")).to_have_attribute("lang", "th")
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
    labels = page.locator(".settings h3, .settings .text b, section h2")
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
        page = settings(browser, form)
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
