# DEC-20261219-546fe1 The contract ships as a Rust crate from a git tag and a WIT package on GHCR

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-contract branch.

**When** 2026-12-03

**What** contract/ is the nightglass-plugin crate, with its own empty workspace table, the WIT and generated bindings, and one Cargo feature per optional interface. Rust plugins depend on it at a contract-v tag. Other languages fetch the same WIT from ghcr.io/marcdownhq/nightglass with wkg, using registries.toml.

**Why** Rust authors get bindings and the export macro without running wit-bindgen, and authors in other languages get the identical WIT. The file is named registries.toml because wkg reads wkg.toml as a project manifest. Why the crate is taken from git rather than crates.io is not recorded.

**Where** `contract/Cargo.toml` `contract/src/lib.rs` `contract/registries.toml` `contract/.gitignore`

**Tests** `.github/workflows/contract.yml` runs Clippy for each feature set, builds the WIT package and checks that the tag, crate and WIT versions agree before publishing.

**Evidence** 02629e3 (2026-12-03) created the crate and moved the example onto it. b8217c1 (2026-12-03) published the contract to ghcr.io on contract-v tags. 0d86889 (2026-12-03) renamed the registry file away from wkg.toml. 43083bc (2026-12-03) made features bring only bindings and export! name the interfaces.

**Revisit** If the crate is published to crates.io, or the WIT moves to another registry.

**Alternatives** Publishing to crates.io, or asking every plugin to generate bindings itself.

**Consequences** Contract releases are git tags independent of app versions, and the lockfile of this library crate stays untracked.
