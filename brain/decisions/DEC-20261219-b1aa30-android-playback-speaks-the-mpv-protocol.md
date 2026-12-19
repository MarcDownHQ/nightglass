# DEC-20261219-b1aa30 Android playback answers the page as mpv does

**Kind** ADR

**Status** active

**Who** mirecalu built the Android port. The maintainer extended it.

**When** 2026-11-14

**What** On Android, Media3 (ExoPlayer) plays in a surface under the transparent webview. PlayerPlugin.kt accepts the commands the page sends to mpv and emits the same `mpv` events, and android.rs exposes the desktop command names.

**Why** The page was written for mpv. Keeping its commands and events lets one player store drive both backends, as android.rs and PlayerPlugin.kt state. 92cb48c built the port that way.

**Where** `windows/src-tauri/src/android.rs#plugin` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#PlayerPlugin`

**Tests** No automated check runs the player. `.github/workflows/android.yml` builds both ABIs.

**Evidence** 92cb48c (2026-11-14) "Android TV port: ExoPlayer playback". 1437ec2 (2026-12-08) added absolute seeks and speed to mpv and Media3 alike. 6bd4749 (2026-12-13) handled system bars, rotation and Back. 67ec370 (2026-12-13) sent MediaDrm license requests through the provider.

**Revisit** If the page gets a player interface of its own.

**Alternatives** None recorded in the history. libmpv on Android or a separate player API for the page are the obvious ones.

**Consequences** Kotlin must keep mpv's property names and units, and must map or ignore each mpv option the page sends.
