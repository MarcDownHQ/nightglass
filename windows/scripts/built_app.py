from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
SCENE = (ROOT.parent / ".repo/scenes/live.js").read_text()


def serve(route):
    url = urlparse(route.request.url)
    path = (DIST / (url.path.lstrip("/") or "index.html")).resolve()
    if url.netloc == "app.invalid" and path.is_relative_to(DIST) and path.is_file():
        route.fulfill(path=path)
    else:
        route.abort()
