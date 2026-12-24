# DEC-20261219-bfd4d5 Window permissions are granted per platform

**Kind** Rule

**Status** active

**Who** Guillaume Marchand wrote the desktop capability. mirecalu added the Android one.

**When** 2026-11-06

**What** The desktop capability covers the main and PiP windows and grants the window controls the frameless interface uses (drag, resize, minimize, maximize, close, fullscreen, always on top, size and position), plus the updater, notifications and dialogs. The Android capability grants only fullscreen, size queries, notifications and dialogs.

**Why** The main window has no system decorations, so the page draws its own title bar and needs those calls. PiP is a separate always-on-top window. Android has one window that fills the screen and no updater. The commits give no other reason.

**Where** `windows/src-tauri/capabilities/default.json` `windows/src-tauri/capabilities/mobile.json` `windows/src-tauri/tauri.conf.json#decorations`

**Tests** No automated check. Cited: `windows/src-tauri/capabilities/default.json`.

**Evidence** d8b948b (2026-11-06) created the desktop capability. e6fa50f (2026-11-06) added the updater, f3e94cd (2026-11-08) the PiP window, 7fe2b35 (2026-11-09) resizing. 92cb48c (2026-11-14) added the Android capability.

**Revisit** When the page needs another window API.
