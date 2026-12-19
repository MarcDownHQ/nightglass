# DEC-20261219-ba00a3 One app icon source, linked at the root and copied by the site

**Kind** Rule

**Status** active

**Who** Guillaume Marchand drew the icon. The maintainer linked it at the root and reused it on the site.

**When** 2026-11-08

**What** `windows/src-tauri/icons/source.svg` is the icon, from which the Tauri icon command renders every platform size. `icon.svg` at the root links to it, and the site serves a byte-identical copy as its favicon with a 256 px PNG for touch icons.

**Why** unknown: beyond the subject of 95cec1a, "expose the app icon", no commit gives a reason. The site copy is a file rather than a link, so it does not follow a change to the source.

**Where** `windows/src-tauri/icons/source.svg` `icon.*` `site/public/favicon.svg` `site/public/apple-touch-icon.png` `windows/src-tauri/icons/*`

**Tests** No automated check keeps `site/public/favicon.svg` identical to the source. No automated check. `windows/src-tauri/tauri.conf.json` lists the bundle icons.

**Evidence** b9e0b96 (2026-11-08) "New logo: crescent moon on a night tile". 1da2d2d (2026-12-13) added the favicon and touch icon with the site. 95cec1a (2026-12-14) linked the icon at the root. d8b948b (2026-11-06) added the first icon set. b9e0b96 (2026-11-08) "Nouveau logo : croissant de lune sur fond nuit" (new logo: crescent moon on a night background).

**Revisit** If the icon is redrawn, when the site copy and PNG must be regenerated.
