# DEC-20261219-45578f Desktop controls follow logical window dimensions and display scale

**Kind** Rule

**Status** active

**Who** The viewer reported rendering errors in scaled and tiled windows. The implementation selects breakpoints from the measured space needed by each control group.

**When** 2026-12-19

**What** Use a separate movie page at 900 CSS pixels or narrower, a category chooser at 640 or narrower, and a two-hour guide in narrow panels. Recompute native video placement when display scale changes at the same logical dimensions.

**Why** Side panels could squeeze content to zero width. The native video surface uses physical pixels, so equal CSS dimensions can need a different placement.

**Where** `windows/src/lib/AddSource.svelte`, `windows/src/lib/ChannelPicker.svelte`, `windows/src/lib/ContextMenu.svelte`, `windows/src/lib/DesktopShell.svelte`, `windows/src/lib/EpgMatchDialog.svelte`, `windows/src/lib/GuideView.svelte`, `windows/src/lib/HelpDialog.svelte`, `windows/src/lib/HomeView.svelte`, `windows/src/lib/LiveDetails.svelte`, `windows/src/lib/LiveView.svelte`, `windows/src/lib/Menu.svelte`, `windows/src/lib/Modal.svelte`, `windows/src/lib/MovieDetail.svelte`, `windows/src/lib/MoviesView.svelte`, `windows/src/lib/MultiView.svelte`, `windows/src/lib/NavRail.svelte`, `windows/src/lib/OrganizeDialog.svelte`, `windows/src/lib/PlayerScreen.svelte`, `windows/src/lib/Plugins.svelte`, `windows/src/lib/PosterBrowser.svelte`, `windows/src/lib/PromptDialog.svelte`, `windows/src/lib/SearchPalette.svelte`, `windows/src/lib/SeriesDetail.svelte`, `windows/src/lib/SettingsDialog.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/TitleBar.svelte`, `windows/src/lib/video.svelte.ts#videoHole`.

**Tests** `windows/src/lib/menuPlacement.test.ts`, `windows/src/lib/tileLayout.test.ts`, `windows/src/lib/video.svelte.test.ts`.

**Evidence** Headless resizing from a large desktop to 380 by 250 CSS pixels in English and French and the physical placement regression test.

**Revisit** Revisit with changes to window minimums, interface zoom or the number of player actions.
