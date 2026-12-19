# DEC-20261219-a510b8 A same-signer migration APK moves Android data to the new ID

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-updates branch.

**When** 2026-12-15

**What** The Gradle property `nightglassMigration` builds the app under the old ID as Nightglass Migration, which alone enables an exported provider. The new app reads portable files from it (sources, data key, preferences, plugins and plugin data) only when both packages share a signer, stages them, resumes an interrupted copy and never replaces existing data.

**Why** Android keeps the old and new IDs in separate sandboxes, so the new app cannot read the old one's data. Installing a same-key update over the old app is the only way to expose those files, and the signer check keeps other apps out.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MigrationProvider.kt#MigrationProvider` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MigrationFiles.kt#MigrationFiles` `windows/src-tauri/gen/android/app/build.gradle.kts#nightglassMigration` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml#MigrationProvider` `windows/src-tauri/src/android.rs#android_migration` `windows/scripts/android.sh` `.github/workflows/android.yml`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/MigrationFilesTest.kt`, run by the Gradle unit test task in `.github/workflows/android.yml`, and `windows/src/lib/androidMigration.test.ts`. The migration step in `.github/workflows/android.yml` reads both manifests with apkanalyzer and runs the Gradle transfer tests.

**Evidence** 61f7261 (2026-12-15) "Copy settings, encrypted sources and plugins through a same-signer Android migration APK". a9cec21 (2026-12-15) tested selection, failures and recovery on the JVM. Recorded for viewers in the 0.19.0 changelog. 61f7261 (2026-12-15) "Copy settings, encrypted sources and plugins through a same-signer Android migration APK". 569ffb6 (2026-12-16) "Check both Android identities, provider manifests and signatures before upload".

**Revisit** Once no supported installation still uses the old ID.

**Alternatives** None recorded in the history. The manual JSON export would move the same data but holds passwords in clear.

**Consequences** Each release ships a migration APK per ABI signed with the same key, and the old app stays installed until the viewer removes it.
