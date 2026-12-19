# DEC-20261219-e030c5 The app ID is dev.marcdown.nightglass, and desktop moves the old profile

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-updates and keychain-warning branches.

**When** 2026-12-15

**What** Every platform uses `dev.marcdown.nightglass`. On desktop a Tauri plugin that runs before any window opens renames each old `com.marcdownhq.nightglass` data, config, cache and macOS WebKit directory when the new one is absent, never merging. A cache that cannot move does not stop startup. Linux and macOS release builds copy the data key from the old keyring service when the new one has none.

**Why** The Android README gives the reason: the GitHub APK uses the same ID as Google Play. Moving whole directories keeps sources, plugins and WebView preferences without merging two installations.

**Where** `windows/src-tauri/src/migration.rs#migrate` `windows/src-tauri/src/migration.rs#plugin` `windows/src-tauri/tauri.conf.json#identifier`

**Tests** moves_the_whole_profile_once_and_never_merges_two_installations in `windows/src-tauri/src/migration.rs`, and only_a_readable_previous_key_is_copied in `windows/src-tauri/src/sources.rs`.

**Evidence** 9ac0286 (2026-12-15) "Use dev.marcdown.nightglass and migrate desktop profiles before creating windows". 75fe3d3 (2026-12-15) tested the migration. 2c1b72d (2026-12-16) allowed startup when the old cache cannot move. 48a8e0a (2026-12-18) separated the Keychain migration. Recorded for viewers in the 0.19.0 changelog.

**Revisit** If the identifier changes again.

**Alternatives** Keeping the old ID for GitHub builds while the store used the new one.

**Consequences** Android cannot rename a package, which needed the migration APK, and Windows keeps using the user's DPAPI credentials unchanged.
