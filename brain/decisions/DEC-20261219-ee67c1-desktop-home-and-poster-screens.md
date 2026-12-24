# DEC-20261219-ee67c1 Desktop Home, Movies and Series screens

**Kind** Rule

**Status** active

**Who** Guillaume Marchand built the screens. mirecalu added film pages in the Android TV port, and the maintainer added the programme highlights.

**When** 2026-11-06

**What** Home opens on the last channel, Continue watching, favourites, recent channels, current and coming programmes and highlights, and hides empty rows. Movies and Series are poster grids with My list and resume. A film or series opens its own page with plot, cast and trailer before it plays.

**Why** unknown: the commits describe the features without a reason for their layout. DESIGN.md's screen table now states what each screen holds.

**Where** `windows/src/lib/HomeView.svelte` `windows/src/lib/Highlights.svelte` `windows/src/lib/MoviesView.svelte` `windows/src/lib/SeriesView.svelte` `windows/src/lib/PosterBrowser.svelte` `windows/src/lib/MovieDetail.svelte` `windows/src/lib/SeriesDetail.svelte`

**Tests** No automated check covers the screens. `windows/src/lib/episodes.test.ts` covers the episode labels they show.

**Evidence** cf965ee (2026-11-06) Guide, Movies, Series and Search screens on Windows. feacf24 (2026-11-07) Home with last channel, recents, favourites, resume and reminders. 92cb48c (2026-11-14) mirecalu's film and series pages. 4b494a4 (2026-12-13) desktop Home with programme highlights.

**Revisit** If DESIGN.md changes the screen table.
