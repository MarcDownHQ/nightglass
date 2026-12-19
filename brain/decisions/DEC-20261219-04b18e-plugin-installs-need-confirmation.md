# DEC-20261219-04b18e Plugin installs and updates need the viewer's confirmation

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-manager and plugin-updates branches.

**When** 2026-12-15

**What** Dropping .wasm files on the desktop window lists their filenames and installs them only after a warning to install only trusted plugins; duplicate or line-broken filenames are refused first. Updates are checked only on request, for plugins that publish an update feed, and install only the confirmed version and checksum.

**Why** The confirmation says to install only plugins you trust and that files with the same name are replaced. The changelog for the update checks says the viewer chooses whether to install the new version.

**Where** `windows/src/lib/pluginFiles.ts#confirmDrop` `windows/src/lib/pluginFiles.ts#installFiles` `windows/src/lib/pluginFiles.ts#checkPlugin` `windows/src/lib/Plugins.svelte` `windows/src-tauri/src/plugin_update.rs#Release.newer` `windows/src-tauri/src/plugin_update.rs#apply`

**Tests** `windows/src/lib/pluginFiles.test.ts` covers filtering, ambiguous drops, declined or missing updates, closed views and the values passed to the updater. The tests in `windows/src-tauri/src/plugin_update.rs` and `windows/src/lib/pluginFiles.test.ts`.

**Evidence** 2c3f431 (2026-12-12) add, remove and reload plugins from Sources. 9e50874 (2026-12-15) "Confirm desktop plugin drops and offer manual updates in all three interfaces". 9e6ace5 (2026-12-16) disambiguate desktop drops. 8977d59 (2026-12-15) "Check HTTPS manifests and validate the approved release before replacing a plugin". 75fe3d3 (2026-12-15) exercised verified replacements. 51d279d (2026-12-16) rejected stale replacements. c0deef9 (2026-12-16) covered manual removal during a download.

**Revisit** If plugins gain publisher signatures the app can verify.
