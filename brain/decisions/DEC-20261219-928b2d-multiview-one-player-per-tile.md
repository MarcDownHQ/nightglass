# DEC-20261219-928b2d Multi-view runs one mpv per tile and lays them out for the most picture

**Kind** Rule

**Status** active

**Who** Guillaume Marchand built multi-view. The maintainer added the arrangements.

**When** 2026-11-07

**What** Desktop multi-view stops the main player and opens two or four channels, each in its own mpv instance, with only the active tile audible. Tiles keep their identity when the grid moves them. The equal or main arrangement gives the most picture for the window's shape, and a protected tile decodes at 540p up to 540 pixels high and 720p above, matching the core's height cap.

**Why** 464da74 introduced multi-view with one mpv instance per tile. e113921 lays tiles out side by side at full height or with a main tile taking three quarters, and remembers count and arrangement. decodedHeight mirrors the core so the layout knows what will be decoded.

**Where** `windows/src/lib/tilesState.svelte.ts#MultiView` `windows/src/lib/tileLayout.ts#tileGrid` `windows/src/lib/tileLayout.ts#decodedHeight` `windows/src/lib/MultiView.svelte` `windows/src-tauri/src/tiles.rs#MAX` `windows/src-tauri/src/tiles.rs#tile_play` `windows/src-tauri/src/lib.rs#tile_play`

**Tests** `windows/src/lib/tilesState.test.ts` covers promotion, closing, placement and returning to Live. `windows/src/lib/tileLayout.test.ts` covers both arrangements and the decode heights. `windows/src/lib/tilesState.test.ts` and `windows/src/lib/tileLayout.test.ts` cover the page side. No Rust test.

**Evidence** 464da74 (2026-11-07) "Lot 3": multi-view of 2 or 4 channels, one mpv per tile. e113921 (2026-12-06) equal or main arrangement, remembered. 5626295 (2026-12-13) restore the Live channel after tile teardown. 464da74 (2026-11-07) "multi-vue" (multi-view). 92cb48c (2026-11-14) added the Android stand-ins. 82245eb (2026-12-06) gave each tile its subtitles. 614afe4 (2026-12-09) shared multi-view tile by tile in sync.

**Revisit** If tiles move to one compositor instead of separate players.
