# DEC-20261219-2b490d TV episode navigation

**Kind** Rule

**Status** active

**Who** The viewer requested a season count, scroll cues and focus that stays on screen. The implementation uses the gamepad repeat interval as a default.

**When** 2026-12-19

**What** Show the selected season's episode count and indicate which directions have more content. Reveal the focused episode immediately. Traverse adjacent rows directly and space held Up or Down repeats by at least 110 ms. Distinct taps and direction changes still respond immediately.

**Why** Rapid presses on remotes that send separate key events restart smooth scrolling. Focus can move several rows past the bottom before the animation catches up.

**Where** `windows/src/tv/TvSeriesPage.svelte#step`, `windows/src/tv/focus.ts#pace`, `windows/src/tv/TvSeriesPage.svelte#watchList`, `windows/src/tv/focus.ts#reveal`.

**Tests** `windows/scripts/check-tv-episodes.py` uses `windows/scripts/built_app.py` to check the production UI with motion enabled, including season changes, rapid key presses and held keys.

**Evidence** Reproduced focus below the list on the ninth row of a 30-episode season at 960 by 540. The same sequence keeps every focused row visible with immediate scrolling.

**Revisit** If Android remotes need a different repeat interval or the list becomes virtualized.
