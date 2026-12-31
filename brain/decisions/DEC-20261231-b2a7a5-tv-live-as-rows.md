# DEC-20261231-b2a7a5 TV Live as rows of channels

**Kind** Rule

**Status** active

**Who** Guillaume Marchand asked for channel tiles to walk through for each group of live channels on TV instead of lists, for the channel number and the favorite star on them, and for a look between Netflix and Canal+. The agent chose everything else named here.

**When** 2026-12-31

**What** TV Live has two views, and the button beside Search switches between them. The list stays the default, and the choice is kept on the device. As tiles, Live has one row for each favorites list, the recent channels and each category, in the order of the list, without the empty ones. All channels come last. Above the rows are the channel the focus is on, as on Home, and one button per row that goes to it. A row holds 20 channels at most, then **See all** opens the whole category as a wall of three columns, and Back returns to that row. Zapping goes through the whole category, not only the 20. Arrows do not leave a row by its end or the rows by the bottom.

**Why** A row shows the logos and lets viewers pass from one theme to the next without opening each one. A list stays quicker to search by name in a long category, so nobody loses it by updating. A category can hold thousands of channels, and each tile in a row is drawn even out of view. Without closed ends, Right on the last tile of a short row jumps to another row.

**Where** `windows/src/tv/TvLiveRows.svelte` `windows/src/tv/TvStage.svelte` `windows/src/tv/TvLive.svelte` `windows/src/tv/TvChannelCard.svelte` `windows/src/tv/TvHome.svelte` `windows/src/lib/liveTabs.svelte.ts#LiveRow` `windows/src/lib/options.svelte.ts` `windows/src/lib/VirtualList.svelte` `windows/src/lib/fr.ts` `windows/src/lib/th.ts`

**Tests** `windows/scripts/check-tv-live.py` walks the built interface with arrows, OK and Back: rows, themes, the wall, the return from a channel, held OK, a new favorite, a hidden channel and the kept choice. `windows/src/lib/tilesState.test.ts` covers the order and the content of the rows.

**Evidence** Requests of 2026-12-31, after a trial in the Google TV emulator. There, a source of 20,000 channels in 300 categories opened in 145 ms and took 42 ms per row at the median, in a debug build. Not measured on a television.

**Revisit** If viewers prefer the tiles enough to make them the default, or if rows are slow on a television.
