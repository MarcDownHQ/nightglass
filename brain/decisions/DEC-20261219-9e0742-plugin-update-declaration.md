# DEC-20261219-9e0742 Plugin updates are declared in a custom section the host alone reads

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-updates branch.

**When** 2026-12-15

**What** A plugin opts into updates with one nightglass.update custom section of at most 4096 bytes of JSON naming its version and an https manifest URL without credentials, query or fragment. Missing, invalid or duplicate declarations disable checks. Only the native host reads the manifest URL, and the component's SHA-256 is kept to detect a changed file.

**Why** Update metadata stays independent of WIT versions, private plugins generate no update traffic, and the WebView never learns the feed address.

**Where** `windows/plugin-host/src/update.rs#UpdateSource`

**Tests** `windows/plugin-host/tests/example.rs` reads the example's declaration and checks that the manifest URL is not serialized.

**Evidence** c757767 (2026-12-15) "Read optional public update metadata from WebAssembly components". 51d279d (2026-12-16) validated one component snapshot and rejected stale replacements.

**Revisit** If plugins move to a signed update feed.
