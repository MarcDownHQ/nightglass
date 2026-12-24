# DEC-20261219-863800 One context menu at the pointer; label menus stay inside the window

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the right-click menu. The maintainer added menu placement.

**When** 2026-11-07

**What** Right-clicking a channel, category or programme opens a single context menu at the pointer, with the same entries wherever the item is listed. A label menu (tracks, subtitles, source picker) opens below its label when it fits or when there is more room below, else above, aligned to the label's right edge, inside the window and no taller than 60% of it.

**Why** f9e94ff: a menu at the foot of a scrolling panel opened below the visible edge and overflowed to the left, so live subtitles showed only a line. cf246ef added right-click on channels and categories.

**Where** `windows/src/lib/menuState.svelte.ts#contextMenu` `windows/src/lib/ContextMenu.svelte` `windows/src/lib/channelMenu.ts#openChannelMenu` `windows/src/lib/menuPlacement.ts#menuPlacement` `windows/src/lib/Menu.svelte`

**Tests** `windows/src/lib/menuPlacement.test.ts` covers below, above, horizontal clamping and the height cap. No test covers the context menu entries.

**Evidence** cf246ef (2026-11-07) "Lot 1": right-click menu on channels and categories. f9e94ff (2026-12-06) menus placed against the window. 95fd970 (2026-12-06) tests.

**Revisit** If menus need to extend beyond the window.
