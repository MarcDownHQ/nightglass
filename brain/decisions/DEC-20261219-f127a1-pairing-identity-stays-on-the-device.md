# DEC-20261219-f127a1 The nearby pairing identity stays on the device

**Kind** Rule

**Status** active

**Who** The maintainer, on the ux-handoff and plugin-updates branches.

**When** 2026-12-14

**What** The pairing identity (the device's secret key and its trusted peers) is sealed with the source key in `sources.nearby` beside the sources file. Android cloud backup and device transfer exclude it and its temporary file, and the migration APK copies only the sources, data key, preferences, plugins and plugin data.

**Why** unknown beyond the brain's statement in architecture/storage.md that discovery consent, pairing identity and handoff state stay local. The commits that added the exclusions give no reason.

**Where** `windows/src-tauri/src/nearby.rs#Devices.save` `windows/src-tauri/gen/android/app/src/main/res/xml/backup_rules.xml` `windows/src-tauri/gen/android/app/src/main/res/xml/data_extraction_rules.xml` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MigrationFiles.kt#portable`

**Tests** onlyPortableFiles in `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/MigrationFilesTest.kt`. No test reads the backup rules.

**Evidence** 3c80c3f (2026-12-14) added pairing. 33720c3 (2026-12-14) added the backup and extraction rules. 61f7261 (2026-12-15) limited the migration to portable files.

**Revisit** If paired devices should follow a viewer to a new device.
