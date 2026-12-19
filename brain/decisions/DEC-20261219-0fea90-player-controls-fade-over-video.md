# DEC-20261219-0fea90 Full-frame player with controls that fade

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-06

**What** Playback fills the window with the picture. Channel, times, tracks, buffer bar, stop, minimize and record sit in bars that fade while the pointer rests. HudPanel, ProgressLine, StopButton and SignalBars are its shared parts, with stream health on a scale of 0 to 5.

**Why** DESIGN.md: keep video central, avoid effects on the video itself, and hide controls when the pointer is idle.

**Where** `windows/src/lib/PlayerScreen.svelte` `windows/src/lib/HudPanel.svelte` `windows/src/lib/ProgressLine.svelte` `windows/src/lib/StopButton.svelte` `windows/src/lib/SignalBars.svelte`

**Tests** No automated check covers the screen. `windows/src/lib/tilesState.test.ts` drives the player store it renders.

**Evidence** d8b948b (2026-11-06) fullscreen player with audio and subtitle tracks. 95ea233 (2026-11-08) "Refonte, lot 3": full screen, and Reduce returns to the preview. DESIGN.md lists the player's contents.

**Revisit** If desktop playback needs controls that stay visible.
