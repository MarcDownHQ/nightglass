# DEC-20261219-1ba6bd Plugins arrive by file, link or one-use LAN transfer

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-install branch.

**When** 2026-12-13

**What** A plugin can come from a document, an HTTPS link (or plain HTTP to a private or loopback IPv4 address), or an upload page served on the local network for five minutes. Each path checks the filename, a 16 MiB limit and the Wasm header, then uses the same install.

**Why** 67ec370 added installs from files, URLs and confirmed LAN transfers for TV controls. A TV may lack a working file picker: some Android TV builds ship a placeholder that only shows a "no app" message. The commits give no reason for the exact limits.

**Where** `windows/src-tauri/src/plugin_transfer.rs#allowed` `windows/src-tauri/src/plugin_transfer.rs#filename` `windows/src-tauri/src/send-plugin.html`

**Tests** The unit tests in `windows/src-tauri/src/plugin_transfer.rs`.

**Evidence** 67ec370 (2026-12-13) added the transfer and the upload page. 8977d59 (2026-12-15) and 51d279d (2026-12-16) tightened the install path. The limits are documented in brain/architecture/plugins.md.

**Revisit** If plugins grow past 16 MiB or a store channel replaces sideloaded plugins.
