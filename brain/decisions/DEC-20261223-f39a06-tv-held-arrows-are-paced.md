# DEC-20261223-f39a06 Held arrows on TV move the focus at a pace the screen can follow

**Kind** Rule

**Status** active

**Who** A viewer reported glitches when holding an arrow in season lists and poster walls. The implementation extends the 110 ms interval of DEC-20261219-2b490d as a default.

**When** 2026-12-23

**What** On every TV screen a repeating arrow moves the focus at most once every 110 ms. A press within 400 ms of the last move scrolls at once instead of smoothly. Virtual lists render the rows around the focus before the next key. Categories and seasons open when a lone press reaches them. When arrows follow fast, only the one the focus rests on for 220 ms opens, or the one another key is pressed on.

**Why** Some remotes send a held arrow as separate presses. Each restarted a smooth scroll, the focus ran ahead of the rendered rows and left the wall for the category list. Opening every category passed rebuilt the wall each time, and a slow box kept moving after the key came up.

**Where** `windows/src/tv/focus.ts#pace` `windows/src/tv/focus.ts#onRest` `windows/src/lib/VirtualList.svelte#focused` `windows/src/tv/TvSeriesPage.svelte#step` `windows/src/tv/TvBrowse.svelte` `windows/src/tv/TvLive.svelte`

**Tests** `windows/scripts/check-tv-scroll.py` holds arrows both ways in a poster wall, the categories and the seasons. `windows/scripts/check-tv-episodes.py` covers the episode list.

**Evidence** With 50 separate presses 50 ms apart in a wall of 1,500 films, the focused poster was out of view in 106 of 180 frames and the focus ended in the categories. The same sequence now moves one row per press, always in view.

**Revisit** If long channel lists need to go faster when an arrow stays held.
