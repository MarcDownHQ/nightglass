# DEC-20261219-39e1a4 Updates are offered, never forced

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the signed Windows updater. The maintainer added the macOS and Linux relaunch and sideloaded Android updates.

**When** 2026-11-06

**What** Release builds check for a new version at launch and show it in the title bar or settings; nothing installs until the viewer asks. Desktop installs through Tauri's signed updater and relaunches. On Android only a sideloaded copy is offered an APK, handed to the system installer. Development builds and failed checks offer nothing.

**Why** The class comment states that new versions are offered, never forced. e6fa50f: the app reads latest.json of the latest release, offers it in the title bar, and a click downloads, verifies the signature, installs and restarts. brain/architecture/distribution.md: Android has no Tauri updater.

**Where** `windows/src/lib/updater.svelte.ts#Updater`

**Tests** `windows/src/lib/updater.test.ts` covers the desktop relaunch, failed installs and the Android check, install and permission messages.

**Evidence** e6fa50f (2026-11-06) signed updates in the Windows app. 9664e7b (2026-12-18) relaunch after installing on macOS and Linux. f66cfbe (2026-12-18) the APK update in phone and TV settings.

**Revisit** If a store distribution takes over updates on a platform.
