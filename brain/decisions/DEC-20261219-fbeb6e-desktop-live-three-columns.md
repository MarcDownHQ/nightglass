# DEC-20261219-fbeb6e Desktop Live in three columns over a virtual list

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer shared the channel picker with multi-view and the player.

**When** 2026-11-08

**What** Live shows categories on the left (filter, favourites lists, Recent, All, pinned, Hidden), channels in the centre with a favourite star, and a preview on the right with now, next and reminders. Channel lists render only the rows in view. One ChannelPicker serves Live, multi-view and the player.

**Why** ae33f95 replaced the tab row, the menu button and the Now and Next panel with three columns. The VirtualList comment: providers list tens of thousands of channels.

**Where** `windows/src/lib/LiveView.svelte` `windows/src/lib/CategorySidebar.svelte` `windows/src/lib/LiveDetails.svelte` `windows/src/lib/ChannelPicker.svelte` `windows/src/lib/VirtualList.svelte`

**Tests** `windows/src/lib/tilesState.test.ts` covers per-picker filtering and mounting Live once its surface is visible.

**Evidence** d8b948b (2026-11-06) virtual channel list. ae33f95 (2026-11-08) "Refonte, lot 2": Live in three columns. 173aa27 (2026-12-13) "Share the desktop channel picker".

**Revisit** If DESIGN.md changes the Live layout.
