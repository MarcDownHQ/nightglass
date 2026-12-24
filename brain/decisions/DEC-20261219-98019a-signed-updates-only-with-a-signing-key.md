# DEC-20261219-98019a Desktop updates are signed and built only with the update key

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the updater for Windows. The maintainer extended it to the Linux packages and added the relaunch.

**When** 2026-11-06

**What** The Tauri updater reads latest.json from the latest GitHub release and verifies downloads with the public key in tauri.conf.json. Builds merge tauri.updater.conf.json only when TAURI_SIGNING_PRIVATE_KEY is set. Android drops the updater plugin. macOS and Linux relaunch after installing, while Windows' passive installer restarts the app itself.

**Why** e6fa50f: the app offers the new version, downloads the installer, checks its signature, installs and restarts. The macOS workflow notes that forks have no update key, so they build without updater artifacts. 9664e7b: only the Windows installer restarts the app, so macOS stayed at 100% on the old version.

**Where** `windows/src-tauri/tauri.updater.conf.json` `windows/src-tauri/tauri.conf.json#pubkey` `windows/src-tauri/tauri.android.conf.json#updater` `windows/src-tauri/src/lib.rs#relaunch` `.github/workflows/windows.yml` `.github/workflows/macos.yml` `.github/workflows/linux.yml` `.github/workflows/release.yml`

**Tests** `windows/src/lib/updater.test.ts` covers the page. `.github/workflows/windows.yml` and the other platform workflows merge the updater config when the key is present. The install job in `.github/workflows/macos.yml` unpacks and starts the signed update archive. No test installs an update end to end.

**Evidence** e6fa50f (2026-11-06) "Mises à jour signées dans l'app Windows" (signed updates in the Windows app). 92cb48c (2026-11-14) removed the updater on Android. 17a65a2 (2026-11-19) updated the deb and rpm from the app. 9664e7b (2026-12-18) relaunched after installing on macOS and Linux. e6fa50f (2026-11-06) "Signed updates in the Windows app", tested locally from 0.1.0 to 0.1.1. 517b0a0 (2026-11-09) signed the macOS archive, 17a65a2 (2026-11-19) the deb and rpm, and 901b0c2 (2026-12-06) the AppImage. da1d69c (2026-12-08) made a tag fail without the keys.

**Revisit** If the update key rotates or a store build needs its own update path.
