# DEC-20261219-8e037c Back up current sources and explicitly approve missing plugins

**Kind** ADR

**Status** active

**Who** The viewer reported a failed TV export with an Xtream source and plugins. The implementation chose a local fallback file and separate installation approval.

**When** 2026-12-19

**What** Write a version 3 JSON snapshot of the current sources, portable preferences and working provider components. Limit files to 64 MiB with at most 32 MiB of plugins and 16 MiB per plugin. Check Android create and open actions separately. Confirm an app Downloads path if creation is unavailable. Preview once and require a second choice before running plugin code. Keep existing installations.

**Why** Some TVs expose only a placeholder picker. A selected Android document is a URI. The old file omitted plugin binaries, and the saved list could lag changes on screen.

**Where** `brain/impact.json`, `windows/Cargo.lock`, `windows/src-tauri/Cargo.toml`, `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml`, `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt`, `windows/src-tauri/src/android.rs#settings_path`, `windows/src-tauri/src/lib.rs`, `windows/src-tauri/src/plugin_transfer.rs`, `windows/src-tauri/src/plugin_update.rs`, `windows/src-tauri/src/settings.rs#settings_import`, `windows/src-tauri/src/settings_plugins.rs#restore`, `windows/src-tauri/src/sources.rs`, `windows/src/lib/SettingsDialog.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/fr.ts`, `windows/src/lib/settings.ts#exportSettings`, `windows/src/lib/store.svelte.ts`.

**Tests** `windows/src-tauri/src/settings.rs#settings_import`, `windows/src-tauri/src/settings_plugins.rs#restore`, `windows/src/lib/settings.test.ts`.

**Evidence** The failure occurred before choosing a destination. Tests cover a missing picker, old files, single-use previews and conflicting plugin identities.

**Revisit** Revisit when Android changes its storage model or providers need larger binaries or a portable authentication mechanism.

**Alternatives** Relying exclusively on Android document creation would exclude pickerless TVs. Automatically running all embedded components would give a settings file authority to install code.

**Consequences** The explicit export contains plaintext passwords. The fallback is removed on uninstall. Plugin-private data stays local. Missing plugins are staged as one batch. If settings persistence fails after that batch succeeds, the app reports the installed plugins. Export without plugins requires confirmation when collection fails.
