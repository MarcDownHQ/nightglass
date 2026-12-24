# DEC-20261219-d5755e The Widevine module runs in a separate helper process

**Kind** ADR

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-26

**What** nightglass-cdm loads the module and serves a framed protocol on stdin and stdout: two little-endian lengths, a JSON header, then a binary payload. nightglass-drm holds that protocol and the client, with no network or OS-specific playback code. The client fails cleanly if the helper dies or stops answering.

**Why** A module that crashes or hangs takes down only the helper. Keeping the protocol free of OS details lets another host, such as Google's Linux module under an emulator, serve it unchanged.

**Where** `windows/cdm-helper/src/main.rs` `windows/cdm-helper/src/serve.rs` `windows/cdm-helper/src/host.rs` `windows/cdm-helper/Cargo.toml` `windows/drm/src/protocol.rs` `windows/drm/src/client.rs` `windows/drm/src/lib.rs` `windows/drm/Cargo.toml`

**Tests** Unit tests in `windows/cdm-helper/src/serve.rs` and `windows/drm/src/client.rs`. `windows/cdm-helper/tests/widevine.rs` drives the real module only when NIGHTGLASS_WIDEVINE_CDM names it.

**Evidence** 72e0d5e (2026-11-26) "CDM: the module runs in nightglass-cdm, driven by a protocol on stdin/stdout" states both reasons. The ROADMAP keeps the Linux-guest fallback that relies on the same protocol (Backend in nightglass-drm).

**Revisit** When the Linux-guest fallback is built, or if a platform forbids spawning the helper.

**Alternatives** Loading the module in the app process, where a crash or hang would stop the whole app.

**Consequences** Tauri bundles the helper beside the executable, and decoded frames need shared memory because they are too large for the pipe.
