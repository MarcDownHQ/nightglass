# DEC-20261219-a66b5d Repository toolchain

**Kind** Rule

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Pin Node 24.22.2 and Rust 1.97.1 with Wasm, Clippy, rustfmt, LLVM tools and cargo-llvm-cov 0.9.1.

**Why** Use the app CI Node major and the compiler used to validate the existing workspace. The shared fleet compares these versions with its inventory.

**Where** `.github/workflows/android.yml` `.github/workflows/windows.yml` `.github/workflows/macos.yml` `.github/workflows/linux.yml` `.github/workflows/contract.yml` `.mise.toml` `rust-toolchain.toml`

**Tests** The fleet checker reads both files and `mise-tasks/gate` exercises the toolchain.

**Evidence** Nightglass baseline follow-up on 2026-12-19 and the Rust minimum in the app manifest.

**Revisit** When upgrading the build images or the Rust minimum.
