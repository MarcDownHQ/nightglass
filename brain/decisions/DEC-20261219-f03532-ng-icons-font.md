# DEC-20261219-f03532 NG Icons stands in for Segoe Fluent Icons

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the font for macOS, in a commit co-authored with Claude. The maintainer limited Linux and Android to it and used it for the TV interface.

**When** 2026-11-09

**What** Icons are written as Segoe Fluent Icons code points. NG Icons draws those code points with Microsoft's Fluent UI System Icons (MIT) and is bundled. Windows uses Segoe first with NG Icons as the fallback. Linux, Android and the TV interface on every platform use NG Icons alone.

**Why** Segoe only ships with Windows, and keeping its code points means one markup for every platform. On WebKitGTK, asking for the Segoe families made fontconfig return a stand-in text face whose metrics pushed the icons 0.15 em too high, so Linux skips them. Android, which has no Segoe either, follows the same rule; no commit says why it was added there. The TV interface uses glyphs that Segoe Fluent Icons lacks.

**Where** `windows/src/assets/ng-icons.woff2` `windows/src/app.css` `windows/src/tv/tv.css` `windows/scripts/build-icons.py#ICONS`

**Tests** No automated check. `windows/scripts/build-icons.py` rebuilds the font and needs a line for each new icon. No automated check that the table in `windows/scripts/build-icons.py` covers every code point the app uses.

**Evidence** 48f9537 (2026-11-09) "macOS : icônes, barre de titre, raccourcis ⌘, plein écran dans la fenêtre" introduced NG Icons as the fallback when Segoe is missing. ed45e6f (2026-12-06) fixed each glyph's left bearing for FreeType. 319c88c (2026-12-06) "Icônes : sous Linux, NG Icons seule" (Linux uses NG Icons alone) explains the metrics problem, and 160118a (2026-12-13) extended it to Android. 3c075c9 (2026-12-13) set the TV interface to NG Icons. DESIGN.md, Icons. 48f9537 (2026-11-09) "macOS: icons, title bar, Cmd shortcuts, fullscreen in the window". ed45e6f (2026-12-06) gave each glyph its real left margin.

**Revisit** If the app drops Segoe code points or Windows stops shipping Segoe Fluent Icons.
