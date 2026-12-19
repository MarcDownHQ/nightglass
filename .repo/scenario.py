import json
import shutil
import sys
from pathlib import Path
from urllib.parse import urlparse

from evidence import run

PATHS = ("windows/src/", "windows/public/", "windows/index.html", "windows/vite.config.ts",
         "windows/svelte.config.js", "windows/tsconfig.json", "windows/package", "windows/src-tauri/tauri.conf.json")
NODE = True
WORKLOAD = "Node startup and duplicate grouping for 20,000 synthetic channel feeds"
SCENE = "Live channels on desktop, phone and TV"
SCENES = Path(__file__).parent / "scenes"


def install():
    run(sys.executable, "-m", "pip", "install", "playwright==1.66.1")
    run(sys.executable, "-m", "playwright", "install", "--with-deps", "--only-shell", "chromium")


def prepare(root):
    app = root / "windows"
    run("npm", "ci", "--no-audit", "--no-fund", cwd=app)
    run("npm", "run", "build", cwd=app)
    shutil.copyfile(SCENES / "lineup.mjs", app / "lineup.mjs")
    return ["node", "--experimental-strip-types", "windows/lineup.mjs"]


def capture(root):
    from PIL import Image
    from playwright.sync_api import sync_playwright

    dist = root / "windows/dist"
    policy = json.loads((root / "windows/src-tauri/tauri.conf.json").read_text())["app"]["security"]["csp"]

    def serve(route):
        url = urlparse(route.request.url)
        path = (dist / (url.path.lstrip("/") or "index.html")).resolve()
        if url.netloc == "images.invalid":
            route.fulfill(content_type="image/svg+xml", body='<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><circle cx="24" cy="24" r="20" fill="#70cdda"/></svg>')
            return
        if url.netloc != "app.invalid" or not path.is_relative_to(dist) or not path.is_file():
            route.abort()
            return
        headers = {"Content-Security-Policy": policy} if policy and url.path == "/" else {}
        route.fulfill(path=path, headers=headers)

    result = Image.new("RGB", (1670, 1440))
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for form, x, y, width, height in [
            ("desktop", 0, 0, 1280, 720), ("tv", 0, 720, 1280, 720), ("phone", 1280, 0, 390, 844)
        ]:
            page = browser.new_page(viewport=dict(width=width, height=height), locale="en-US",
                                    timezone_id="UTC", user_agent="Android" if form == "phone" else "Linux")
            page.clock.set_fixed_time("2026-01-15T12:00:00Z")
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("**/*", serve)
            page.add_init_script(f"localStorage.interface = '{json.dumps(form)}';" + (SCENES / "live.js").read_text())
            page.goto("https://app.invalid/")
            page.locator(f".form-{form}").get_by_text("North Coast", exact=False).first.wait_for(timeout=10000)
            page.evaluate("document.fonts.ready")
            page.wait_for_function(
                """() => [...document.images].every(img => {
                    const box = img.getBoundingClientRect();
                    return box.bottom <= 0 || box.top >= innerHeight || box.right <= 0 || box.left >= innerWidth
                        || (img.complete && img.naturalWidth > 0);
                })""", timeout=10000)
            page.locator("img:visible").evaluate_all(
                "images => Promise.all(images.filter(img => img.complete).map(img => img.decode()))")
            shot = root / f"{form}.png"
            page.screenshot(path=shot, animations="disabled")
            if errors or page.evaluate("window.violations.length"):
                raise RuntimeError((form, errors, page.evaluate("window.violations")))
            result.paste(Image.open(shot), (x, y))
            page.close()
        browser.close()
    result.save(root / "scene.png")
    return root / "scene.png"
