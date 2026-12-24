# DEC-20261219-e27673 Android draws its launcher icon and TV banner as vectors

**Kind** Rule

**Status** active

**Who** The maintainer. mirecalu wrote the first launcher background.

**When** 2026-12-13

**What** Android uses an adaptive icon whose foreground and monochrome layers are the crescent mark, a layered tile for Android 7 without adaptive masks, the desktop tile's gradient as background, and a 320 by 180 banner with the wordmark for the TV launcher.

**Why** The 0.17.0 changelog: Android launchers show the crescent and star, including when themed icons are enabled. Android 7 has no adaptive masks, so that tile is drawn whole. The TV launcher shows the banner declared in the manifest.

**Where** `windows/src-tauri/gen/android/app/src/main/res/drawable/*` `windows/src-tauri/gen/android/app/src/main/res/mipmap-anydpi/ic_launcher.xml` `windows/src-tauri/gen/android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` `windows/src-tauri/gen/android/app/src/main/res/mipmap-anydpi-v33/ic_launcher.xml` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml#banner`

**Tests** No automated check. Cited: `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml`.

**Evidence** 92cb48c (2026-11-14) added the launcher background. 6bd4749 (2026-12-13) added the TV banner. 3c80c3f (2026-12-14) added the mark and the adaptive icons.

**Revisit** If the desktop icon changes.
