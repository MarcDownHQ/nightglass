# DEC-20261219-6f10b2 The desktop window draws its own title bar, rail and edges

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer split the desktop shell out when interfaces became per device.

**When** 2026-11-06

**What** The desktop window has no system frame. TitleBar shows the screen title, source and search and, except on macOS, which keeps its traffic lights, the window controls. ResizeEdges hands drags at the borders to native resizing except when maximised or fullscreen. NavRail lists the six screens (Ctrl+1 to 6), DesktopShell confirms dropped plugin files, and HelpDialog lists every shortcut on ? or F1.

**Why** The window is transparent so native video can show under the page (d8b948b). 7fe2b35: with the WebView covering the frameless window, Windows never saw the pointer on its edges, hence the resize strips. 00bf6c6 moved navigation to a left rail and kept title, source, search and window controls in the top bar.

**Where** `windows/src/lib/DesktopShell.svelte` `windows/src/lib/TitleBar.svelte` `windows/src/lib/ResizeEdges.svelte` `windows/src/lib/NavRail.svelte` `windows/src/lib/nav.svelte.ts#SECTIONS` `windows/src/lib/HelpDialog.svelte`

**Tests** No automated check covers the window chrome. `windows/src/lib/device.test.ts` covers which devices load this shell.

**Evidence** d8b948b (2026-11-06) transparent window and title bar. 00bf6c6 (2026-11-08) "Refonte, lot 1": left navigation rail. 7fe2b35 (2026-11-09) resizable frameless window. 48f9537 (2026-11-09) macOS title bar and Cmd shortcuts. f21ad6b (2026-12-13) the shell loaded per device.

**Revisit** If Tauri offers native frames that work over a transparent window.
