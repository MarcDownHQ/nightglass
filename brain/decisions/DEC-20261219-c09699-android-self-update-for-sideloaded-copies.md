# DEC-20261219-c09699 Sideloaded Android copies update from the GitHub release

**Kind** Rule

**Status** active

**Who** The maintainer, on the fix/macos-update-relaunch branch.

**When** 2026-12-18

**What** A copy installed without a store reads the same latest.json as the desktop, ignores pre-releases, downloads `nightglass-<abi>.apk` for its installed ABI (aarch64 or armv7) within a size limit into the private updates cache directory, the only path the installer may share, and opens the system installer through the FileProvider. Store installs and the migration build never check. Since the viewer requested manual checks on 2026-12-19, only startup clears downloaded APKs. A manual check must preserve an APK that Android may still be installing.

**Why** Android has no Tauri updater, and the system installer accepts the APK only with the installed app's signature. A store keeps its own installs current. e023cf1 keeps a 32-bit APK on a 64-bit phone 32-bit and reads the feed in bounded chunks.

**Where** `windows/src-tauri/src/apk_update.rs#apk_url` `windows/src-tauri/src/android.rs#install_apk` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#installApk` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#updateSource` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml#REQUEST_INSTALL_PACKAGES` `windows/src-tauri/gen/android/app/src/main/res/xml/file_paths.xml`

**Tests** The unit tests in `windows/src-tauri/src/apk_update.rs` and `windows/src/lib/updater.test.ts`.

**Evidence** df5d949 (2026-12-18) "download and install release APKs for sideloaded copies". e023cf1 (2026-12-18) kept the installed architecture and bounded the feed. The FileProvider and file_paths.xml came with the Tauri template in 92cb48c (2026-11-14).

**Revisit** If Nightglass ships through a store only, or the release asset names change.
