# DEC-20261220-fc5102 Google Play targets Android TV

**Kind** ADR

**Status** active

**Who** The maintainer chose Android TV and Google TV only for Play. The agent chose a release manifest overlay to keep the existing APK distribution.

**When** 2026-12-20

**What** Require Leanback in the Play bundle, exclude the package installation permission and disable the APK updater at both entry points. Sign one bundle for both ARM architectures with the Android release key. Keep 64-bit libraries compatible with 16 KB pages.

**Why** Regular GitHub APKs still serve phones. Google Play manages its own updates and restricts package installation permissions.

**Where** `windows/scripts/android.sh#configure_android_target` `windows/src-tauri/build.rs#main` `windows/src-tauri/gen/android/app/build.gradle.kts#nightglassPlay` `windows/src-tauri/gen/android/app/src/play/AndroidManifest.xml` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#updateSource` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#installApk`

**Tests** `windows/scripts/check-play.py#check_pages` checks the signed artifact, targeting and native libraries. `windows/src/lib/updater.test.ts` covers unavailable updates.

**Evidence** The maintainer requested TV-only distribution on 2026-12-20. See [TV device support](https://developer.android.com/training/tv/get-started/create) and [Play permission policy](https://support.google.com/googleplay/android-developer/answer/12085295).

**Revisit** If Play expands to mobile or a new signer or ABI is required.

**Alternatives** A dedicated TV track permanently separates TV releases. A shared manifest would restrict the GitHub APK too.

**Consequences** Use the bundle command for Play and check the merged manifest before upload. TV listing assets and review apply.
