# DEC-20261219-7f81e8 Desktop video draws under a transparent webview

**Kind** ADR

**Status** active

**Who** Guillaume Marchand built it for Windows and macOS. The maintainer brought it to Linux.

**When** 2026-11-06

**What** Desktop mpv draws into a native surface below a transparent main window: a Win32 child window, an NSView with an OpenGL layer on macOS, or a GtkGLArea in a GtkOverlay on Linux. The page shows the video through a hole it leaves, and PiP moves the same surface into its own window.

**Why** The interface sits on top of native libmpv video. mpv ignores `wid` on macOS and only embeds through it on X11, where its own window would cover the webview, so macOS and Linux draw through mpv's render API instead.

**Where** `windows/src-tauri/src/mpv.rs#video_host` `windows/src-tauri/src/host_macos.rs#video_host` `windows/src-tauri/src/host_linux.rs#video_layer` `windows/src-tauri/tauri.conf.json#transparent` `windows/src-tauri/tauri.macos.conf.json#titleBarStyle` `windows/src-tauri/Cargo.toml` `windows/src/lib/video.svelte.ts#videoHole` `windows/src/lib/video.svelte.ts#backdropClip` `windows/src/lib/video.svelte.ts#VideoHole`

**Tests** No automated check covers placement. `windows/scripts/linux-smoke.sh` starts each packaged Linux build, and the unit tests in `windows/src-tauri/src/mpv.rs` cover only decoded streams and the buffer start. `windows/src/lib/tilesState.test.ts` checks placement in physical pixels after a display change and skips repeated positioning.

**Evidence** d8b948b (2026-11-06) drew mpv in a child window under the transparent page. f3e94cd (2026-11-08) moved that window into the PiP window and back. c1b4491 (2026-11-09) "macOS : prototype de la vidéo sous la WebView" (video under the WebView). a6ba9a5 (2026-11-19) added the Linux GtkGLArea. d6aba21 (2026-12-07) falls back to Apple's software renderer without a GPU. The Tauri `macos-private-api` feature in Cargo.toml enables the transparent macOS webview. d8b948b (2026-11-06) video drawn in a child window under the transparent page. 464da74 (2026-11-07) one hole per multi-view tile. 7fe2b35 (2026-11-09) videoHole follows scrolling.

**Revisit** If libmpv gains native embedding on macOS or Wayland, or the page plays video itself.

**Alternatives** None recorded in the history. The obvious ones are a webview video element or mpv in its own top-level window.

**Consequences** The page must send placement after every move or window change, mpv commands run off the main thread because the video output waits on it on macOS and Linux, and PiP must hand the surface back before its window closes.
