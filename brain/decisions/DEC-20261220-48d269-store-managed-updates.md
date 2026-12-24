# DEC-20261220-48d269 Stores manage their app updates

**Kind** ADR

**Status** active

**Who** The maintainer required store installs to skip the app updater. The agent chose a distribution feature with an additional Mac receipt check.

**When** 2026-12-20

**What** Desktop store packages enable the store-managed Cargo feature. On macOS also check the main bundle for a store receipt. Skip native updater registration and tell the page before mount. Hide update actions when the platform check fails. Android keeps its existing install-source check and the UI also refuses stale installation offers.

**Why** A store install must never be replaced by a direct release through Nightglass. The independent DMG channel still needs its own updates.

**Where** `windows/src-tauri/Cargo.toml` `windows/src-tauri/src/lib.rs#store_managed` `windows/src-tauri/src/lib.rs#app_updates_enabled` `windows/src/main.ts#prepare` `windows/src/lib/updater.svelte.ts#prepare`

**Tests** `windows/src/lib/updater.test.ts` `windows/src-tauri/src/lib.rs#store_build_skips_the_updater_without_a_receipt`

**Evidence** Maintainer request on 2026-12-20 and [Apple receipt location](https://developer.apple.com/documentation/appstorereceipts/validating-receipts-on-the-device).

**Revisit** When a store channel adds a native installer or another distribution marker.

**Alternatives** Checking only the receipt misses builds without one. A UI-only switch leaves a native installation path.

**Consequences** Enable the feature in every desktop store packaging job. This does not prepare a Mac App Store submission or restrict updates to viewer-installed plugins.
