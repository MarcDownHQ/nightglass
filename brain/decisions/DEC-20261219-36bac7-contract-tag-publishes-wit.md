# DEC-20261219-36bac7 A contract tag publishes the WIT package after a version check

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-contract branch.

**When** 2026-12-03

**What** The Contract workflow lints every feature combination of the contract crate for wasm32-wasip2 and builds the WIT package with wkg. A `contract-v*` tag publishes that package to ghcr.io once the tag, the crate and the WIT package name the same version. The Rust crate is used from git at the tag.

**Why** The contract is tagged apart from the app (DEC-20261219-c4a8e6). Plugins resolve the WIT package from the registry and Rust plugins pin the git tag (distribution guide), so the three version numbers must agree.

**Where** `.github/workflows/contract.yml`

**Tests** `.github/workflows/contract.yml` runs Clippy on each feature set and builds the package on every contract PR. The version check runs only on tags.

**Evidence** b8217c1 (2026-12-03) "the contract checked, published on ghcr.io at each contract-v* tag". 0d86889 (2026-12-03) renamed the registry configuration to registries.toml because wkg looked for wkg.toml. b0192e2 (2026-12-11) added the sharing feature to the matrix.

**Revisit** If the crate is published to crates.io or the package moves to another registry.

**Alternatives** Shipping the WIT files only inside the repository, or tagging the contract with the app version.

**Consequences** A contract release needs matching versions in contract/Cargo.toml and the package line of contract/wit/provider.wit, and each new optional feature needs a line in the feature matrix.
