# DEC-20261219-722a08 Settings defaults: Home first, 12-hour refresh, restream off

**Kind** Rule

**Status** active

**Who** Guillaume Marchand chose the start screen, interface size, refresh interval and cinema mode. The maintainer added the restream option.

**When** 2026-11-07

**What** The app opens on Home, reloads catalogues and guides every 12 hours while it runs (0 means at launch only), scales the interface from 70% to 200% in 10% steps, starts with cinema mode on, and keeps restreaming for watch-together off until the viewer turns it on.

**Why** The store reloads on its own for a TV left on, and the zoom comment says it is for a TV across the room. Restreaming passes media to guests and stays opt-in, as DEC-20261219-9656c5 records. unknown: no commit explains the 12-hour value or the zoom bounds.

**Where** `windows/src/lib/options.svelte.ts#Options` `windows/src/lib/SettingsDialog.svelte`

**Tests** No automated check covers these defaults. They live in `windows/src/lib/options.svelte.ts`.

**Evidence** feacf24 (2026-11-07) start screen, fullscreen at launch and interface size. 192e487 (2026-11-07) catalogues and guides reloaded every 12 hours, adjustable. 1a9c540 and 0dfae15 (2026-11-09) cinema mode and the slim channel list. d8d1e5b (2026-12-11) the restream setting.

**Revisit** If providers object to the refresh rate, or restreaming becomes safe to default on.
