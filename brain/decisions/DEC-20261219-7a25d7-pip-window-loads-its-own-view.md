# DEC-20261219-7a25d7 The PiP window loads its own view and none of the app

**Kind** Rule

**Status** active

**Who** Guillaume Marchand, in a commit co-authored with Claude.

**When** 2026-11-08

**What** The desktop mini player is a separate always-on-top window that loads the same page. The entry point checks the window label and mounts only `PipView` in the `pip` window. That view shows hover controls, sends `pip-action` events to the main window, which does the work, and receives `pip-info` with what plays. Dragging the picture moves the window and a double click returns to the app.

**Why** Loading the app's modules in the PiP window would start a second copy of the player, which would stop mpv. Before this change the mini player shrank the main window, so the viewer could no longer change channel; a separate window keeps the app usable behind it.

**Where** `windows/src/PipView.svelte` `windows/src/main.ts`

**Tests** No automated check. The window-label branch in `windows/src/main.ts` carries the rule.

**Evidence** f3e94cd (2026-11-08) "Mini-lecteur dans sa propre fenêtre : l'app reste utilisable" (mini player in its own window, the app stays usable), whose body says the PiP page loads no app module because the player would stop mpv. brain/features/playback.md repeats it.

**Revisit** If playback moves out of the main window's WebView, or the PiP window gets its own player.
