# DEC-20261219-5b8aca The TV interface is drawn for 960 by 540 with safe margins

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** TV screens are laid out for 960 by 540 CSS pixels inside safe margins of 40 by 26 pixels, with an icon rail on the left that shows its labels when focused. On a computer the WebView is zoomed so the window is at least 960 pixels wide, and F11 toggles full screen. The focused control is lit moon white, and pictures gain a ring and come forward.

**Why** tv.css gives 960 by 540 as the CSS size of a 1080p set, read from a sofa. TV sets cut off the edges of the picture, so content stays inside the margins. Zooming a computer window keeps the same drawing when the TV interface runs on a desktop connected to a TV. A lit focus is the only cursor a remote has.

**Where** `windows/src/tv/tv.css` `windows/src/tv/TvShell.svelte#fit` `windows/src/tv/TvRail.svelte`

**Tests** No automated check. `windows/src/tv/tv.css` and the zoom in `windows/src/tv/TvShell.svelte` carry the rule.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" added tv.css, TvShell and TvRail. DESIGN.md, Three interfaces: "Designed at 960 × 540 for viewing from a couch", and TV focus: "Focus lights up".

**Revisit** If 4K TV boxes report a different CSS size, or overscan stops being a concern on supported sets.
