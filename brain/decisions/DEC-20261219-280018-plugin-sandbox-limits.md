# DEC-20261219-280018 Each plugin call runs in a fresh, bounded Wasmtime instance

**Kind** ADR

**Status** active

**Who** The maintainer, on the wasm-plugins branch. Later branches added the per-interface timeouts.

**When** 2026-11-18

**What** Every call gets a new instance with WASI but no files, environment or sockets, at most 256 MiB of memory, and epoch interruption. describe and sharing have ten seconds, filter and license thirty, other calls five minutes. HTTP goes only through the host's Http::send, for http and https, with responses capped at 128 MiB. A plugin that fails to load is reported, not fatal, and a duplicate ID is refused.

**Why** Plugins are third-party code that should reach the network only through the host. Fresh instances and time limits stop one call from leaking state into another or looping forever.

**Where** `windows/plugin-host/src/lib.rs#MEMORY` `windows/plugin-host/Cargo.toml` `windows/core/src/http.rs#SEND_LIMIT`

**Tests** `windows/plugin-host/tests/example.rs` checks that the example cannot read a local file and that a folder with a duplicate and an invalid file still loads.

**Evidence** bf30617 (2026-11-18) set the empty WASI, 256 MB, five-minute limit and load errors. 9ac56ad (2026-11-18) limited Http::send to http and https, and 01460df (2026-11-19) capped responses at 128 MB.

**Revisit** If plugins need persistent connections or more memory for large catalogues.

**Alternatives** Long-lived plugin instances, which would keep state between calls without the storage interface.

**Consequences** State that must survive a call goes through plugin storage, and slow providers must fit the time limits.
