# DEC-20261219-99fd3b NG Sans, a renamed Mona Sans, is bundled on every platform

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** The interface uses one bundled variable face, NG Sans, built from Mona Sans with its weight (200 to 900) and width (75 to 125) axes, and loaded with `font-display: block`. Titles use the wide setting and times and counts the narrow one with tabular figures, whose zero is plain rather than slashed.

**Why** One bundled face looks the same on Windows, macOS, Linux and Android instead of depending on each system's fonts. Mona Sans is under the SIL OFL 1.1, where "Mona" is a reserved font name and a compressed copy is a modified version, so the family must be renamed. A slashed zero reads as code in a clock or channel number.

**Where** `windows/src/assets/ng-sans.woff2` `windows/src/app.css` `windows/scripts/build-font.py`

**Tests** No automated check. `windows/scripts/build-font.py` rebuilds the file from the upstream font. No automated check. Rerun `windows/scripts/build-font.py` against the upstream font to regenerate the asset.

**Evidence** 160118a (2026-12-13) "Refresh typography, shared controls and localized dates" added the font and its build script, whose docstring gives the licence and zero reasons. DESIGN.md, Typography. Before it, 00bf6c6 (2026-11-08) used Segoe UI Variable. 160118a (2026-12-13) "Refresh typography, shared controls and localized dates". DESIGN.md names NG Sans for every platform.

**Revisit** If Mona Sans changes licence, or a script the interface must show is missing from it.
