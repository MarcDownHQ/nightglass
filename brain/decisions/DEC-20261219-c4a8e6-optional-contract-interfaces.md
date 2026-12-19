# DEC-20261219-c4a8e6 The plugin contract grows through optional interfaces

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-contract branch.

**When** 2026-12-03

**What** New plugin capabilities are optional WIT interfaces that the host detects by export. The host keeps a frozen compatibility world for older guests, and the contract is tagged apart from the app.

**Why** A new required field or export would strand plugins that are already compiled. Separate tags let a plugin author target a known interface whatever the app version.

**Where** `contract/wit/provider.wit` `windows/plugin-host/src/lib.rs#has_filter` `windows/plugin-host/wit/0.5.0/provider.wit`

**Tests** `windows/plugin-host/tests/example.rs` loads `windows/plugin-host/tests/fixtures/*.wasm`, built against 0.5.0 and 0.6.0, and the current example.

**Evidence** 98dd20b (2026-12-03) moved the contract to `contract/wit`, and dbea9fe (2026-12-03) made filter and license optional interfaces while 0.5.0 plugins kept loading. Moved from the former brain/decisions.md entry "Extend the plugin contract through optional interfaces".

**Revisit** At the next major contract version, when the core world may be rebased.

**Alternatives** Adding required exports and rebuilding every plugin, or versioning the contract with the app.

**Consequences** Each optional interface needs an export check in the host and a fixture from an older contract.
