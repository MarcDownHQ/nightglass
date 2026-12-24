# DEC-20261219-72f32b Plugins load in the background and install only after the host loads them

**Kind** Rule

**Status** active

**Who** The maintainer, on the wasm-plugins, plugin-install and plugin-updates branches.

**When** 2026-11-19

**What** The registry starts with the built-in providers and scans the plugin folder in the background under a write lock, so commands wait for it. An install loads the component first, refuses a provider ID that is built in or installed from another file, writes a temporary file in the folder and renames it only once the new provider set is complete, then keeps the loaded instance.

**Why** 36ba44a: loading in the background stops the window freezing, and commands wait for the registry instead of missing plugins. The install comment notes that compiling every plugin again is costly on a TV. 51d279d installs the one component snapshot it validated and rejects stale replacements.

**Where** `windows/src-tauri/src/lib.rs#load_plugins` `windows/src-tauri/src/lib.rs#Registry.install`

**Tests** The tests in `windows/src-tauri/src/plugin_update.rs` cover replacements. `windows/src/lib/pluginFiles.test.ts` covers the page.

**Evidence** 36ba44a (2026-11-19) "Plugins chargés en arrière-plan" (plugins loaded in the background). 67ec370 (2026-12-13) installed from files, links and LAN transfers. 51d279d (2026-12-16) validated one snapshot.

**Revisit** If plugin compilation becomes cheap enough to reload the folder on every install.
