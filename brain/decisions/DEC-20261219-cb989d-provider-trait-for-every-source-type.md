# DEC-20261219-cb989d Every source type is a Provider in one registry

**Kind** ADR

**Status** active

**Who** The maintainer, on the provider-registry branch.

**When** 2026-11-18

**What** The Provider trait describes a source type: its form fields and presets, whether a link is resolved at play time, and its catalogue, link, replay and episode calls. Providers indexes them by ID, and the built-in M3U, Xtream and Stalker clients register there without changing their clients.

**Why** Plugins needed to contribute source types on the same footing as the built-in protocols. One trait lets the commands, the source form and the plugin host go through the same calls.

**Where** `windows/core/src/provider.rs#Provider` `windows/core/src/builtin.rs#builtin`

**Tests** Unit tests in `windows/core/src/provider.rs` and `windows/core/src/builtin.rs`.

**Evidence** 6bfcb2b (2026-11-18) "Providers: a common contract for M3U, Xtream and Stalker" added the trait and registry. 943793b (2026-11-18) made a source store a provider ID and its configuration. bf30617 (2026-11-18) plugged Wasm components into the same registry.

**Revisit** If a provider needs a capability that does not fit the trait without breaking plugins.

**Alternatives** Keeping the per-protocol SourceKind enumeration that 943793b removed.

**Consequences** Provider behaviour stays behind the trait, and the plugin host adapts WIT calls to it.
