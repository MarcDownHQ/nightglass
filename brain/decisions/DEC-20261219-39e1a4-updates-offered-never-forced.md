# DEC-20261219-39e1a4 Updates are offered, never forced

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the signed Windows updater. The maintainer added the macOS and Linux relaunch and sideloaded Android updates. On 2026-12-19 the viewer requested a manual check even when current at launch.

**When** 2026-11-06

**What** Release builds check for a new version at launch and on request in Settings. Installation is always a separate choice. Desktop installs through Tauri's signed updater and relaunches. On Android only a sideloaded copy is offered an APK, handed to the system installer. Development builds skip checks. A failed check allows retry and keeps any previous offer.

**Why** The class comment states that new versions are offered, never forced. e6fa50f: the app reads latest.json of the latest release, offers it in the title bar, and a click downloads, verifies the signature, installs and restarts. brain/architecture/distribution.md: Android has no Tauri updater.

**Where** `windows/src/lib/updater.svelte.ts#Updater` `windows/src/App.svelte` `windows/src/lib/SettingsDialog.svelte` `windows/src/lib/TitleBar.svelte` `windows/src/phone/PhoneSettings.svelte` `windows/src/tv/TvSettings.svelte`

**Tests** `windows/src/lib/updater.test.ts` covers the desktop relaunch, failed installs and the Android check, install and permission messages. `windows/scripts/check-exit-updates.py` finds a new version after a current launch in each interface.

**Evidence** e6fa50f (2026-11-06) signed updates in the Windows app. 9664e7b (2026-12-18) relaunch after installing on macOS and Linux. f66cfbe (2026-12-18) the APK update in phone and TV settings.

**Revisit** If a store distribution takes over updates on a platform.
