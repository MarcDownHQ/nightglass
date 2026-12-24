#!/usr/bin/env python3
"""Check local Markdown links and the source lists in the Nightglass brain."""

import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit


def prose_lines(text):
    fence = None
    for line in text.splitlines():
        if fence:
            if re.fullmatch(r" {0,3}" + fence + fence[0] + r"*\s*", line):
                fence = None
            yield ""
        elif match := re.match(r" {0,3}(`{3,}|~{3,})", line):
            fence = match[1]
            yield ""
        else:
            yield re.sub(r"(?<!`)(`+)(?!`).+?(?<!`)\1(?!`)", " ", line)


root = Path(__file__).resolve().parents[1]
files = subprocess.check_output(
    ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
    cwd=root,
    text=True,
)
errors = []
for name in filter(None, files.split("\0")):
    path = root / name
    if not path.exists():  # An unstaged deletion.
        continue
    text = "\n".join(prose_lines(path.read_text(encoding="utf-8")))
    if (
        name.startswith("brain/")
        and not name.startswith("brain/decisions/")
        and path.name not in {"BRAIN.md", "index.md"}
    ):
        sources = text.rsplit("\n## Sources\n", 1)
        if len(sources) != 2 or "](" not in sources[1] or "\n## " in sources[1]:
            errors.append(f"{name}: end with a Sources section linking to the implementation")
    for number, line in enumerate(text.splitlines(), 1):
        for target in re.findall(r"\]\(([^\s)]+)\)", line):
            url = urlsplit(target)
            if url.scheme or url.netloc or not url.path:
                continue
            if not (path.parent / unquote(url.path)).exists():
                errors.append(f"{name}:{number}: broken link to {target}")

for error in errors:
    print(error, file=sys.stderr)
sys.exit(bool(errors))
