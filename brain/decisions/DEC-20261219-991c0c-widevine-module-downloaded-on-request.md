# DEC-20261219-991c0c Google's Widevine module is downloaded only on the viewer's request

**Kind** ADR

**Status** active

**Who** The maintainer, on the widevine-contract branch.

**When** 2026-11-26

**What** Desktop protected playback uses Google's official Widevine CDM, fetched from Google's component update service only when the viewer enables Protected content. Nothing is kept before the size, SHA-256, CRX3 proof from the pinned Widevine key, component ID, manifest version and CDM interface 10 check out. Only the app's own commands install it, never a plugin, and turning the setting off deletes it.

**Why** The module is Google's and is never shipped with the app (third-party notices). Pinning Google's key and rechecking the receipt before each use means a tampered or swapped library never loads.

**Where** `windows/core/src/widevine.rs#install` `windows/core/src/widevine.rs#WIDEVINE_KEY` `windows/src-tauri/src/widevine.rs#widevine_install` `windows/src-tauri/src/lib.rs#playable` `windows/src-tauri/src/android.rs#Widevine` `windows/src/lib/widevine.svelte.ts#Widevine` `windows/src/lib/widevine.svelte.ts#locked` `windows/src/lib/WidevineDialog.svelte`

**Tests** Unit tests in `windows/core/src/widevine.rs` sign CRX3 packages with `windows/core/testdata/crx-test-key.der` and reject a changed byte, another ID, CRX2, a truncated header and another version. An ignored test downloads the real module. `windows/src/lib/widevine.test.ts` covers the setting. protected_content_off_reaches_the_page_as_an_object in `windows/src-tauri/src/lib.rs` covers the failure shape. `windows/src/lib/widevine.test.ts` covers greying out, playing after install, failed installs, cancelled downloads and Android.

**Evidence** a677a06 (2026-11-26) downloaded, verified and stored the CDM. 6b34340 (2026-11-26) made the setting install it and stated that only these commands install it. 149f741 (2026-11-26) added the test key and tests. 6b34340 (2026-11-26) added the setting and its commands. 149f741 (2026-11-26) tested the download and the setting. 9277178 (2026-11-29) routed decoder-only video through the CDM. 67ec370 (2026-12-13) used native Widevine on Android. 8470585 (2026-11-26) the setting, off by default, with its explanation window. 149f741 (2026-11-26) tests for contract 0.5.0 and the download. 67ec370 (2026-12-13) native Widevine on Android.

**Revisit** When the ROADMAP fallback (Google's Linux module in a bundled guest) lands, or Google changes its update service.

**Alternatives** Bundling a CDM with the app, or letting a plugin supply one. Neither is allowed by this design.

**Consequences** Protected titles stay dimmed until the viewer opts in, and Android uses MediaDrm with no download.
