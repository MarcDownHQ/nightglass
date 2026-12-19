# DEC-20261219-9d202f Android migration copies only missing portable preferences

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-updates branch.

**When** 2026-12-15

**What** On the old Android app, the migration build snapshots WebView preferences except discovery consent and the moved-away flag. The new app asks before copying, keeps any preference it already has, reloads plugins and reloads the page once. A failed transfer can be retried.

**Why** The two Android packages have separate sandboxes, so the new app cannot read the old WebView storage. brain/architecture/storage.md: discovery consent and handoff state stay local, and the new app keeps existing preferences.

**Where** `windows/src/lib/androidMigration.ts#androidMigration`

**Tests** `windows/src/lib/androidMigration.test.ts` covers the legacy snapshot, declined transfers, missing-only copies and retries.

**Evidence** 61f7261 (2026-12-15) "Copy settings, encrypted sources and plugins through a same-signer Android migration APK". 75fe3d3 (2026-12-15) tests.

**Revisit** Once no installation under the old application ID remains.
