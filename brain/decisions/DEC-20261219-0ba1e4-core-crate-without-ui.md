# DEC-20261219-0ba1e4 Provider protocols live in a UI-free core crate

**Kind** ADR

**Status** active

**Who** Guillaume Marchand, porting the macOS NightglassCore to Rust.

**When** 2026-11-06

**What** nightglass-core holds the IPTV clients, common models, HTTP, XMLTV and the playback relay with no Tauri or UI dependency. Each client turns its protocol into the common models, so the app never knows where a channel came from.

**Why** The first commit describes the crate as the counterpart of the macOS NightglassCore, with the same source JSON and the Swift tests ported. Keeping it free of UI lets the plugin host, the Tauri app and tests use it alike.

**Where** `windows/core/Cargo.toml` `windows/core/src/lib.rs`

**Tests** Unit tests across `windows/core/src/*.rs` and the integration tests in `windows/core/tests/integration.rs` run without the app.

**Evidence** d8b948b (2026-11-06) introduced nightglass-core as the counterpart of NightglassCore, with M3U, Xtream, Stalker, XMLTV and common models. Its manifest description reads "IPTV clients without UI".

**Revisit** If a protocol client needs app state that cannot be passed in as configuration.

**Alternatives** Implementing the protocols inside src-tauri. The history does not record this being weighed.

**Consequences** Platform-specific code (keyring, mpv, windows) stays in src-tauri, and core depends only on drm among the app crates.
