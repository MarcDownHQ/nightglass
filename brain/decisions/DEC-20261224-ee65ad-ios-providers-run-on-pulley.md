# DEC-20261224-ee65ad iOS runs provider plugins in an interpreter

**Kind** Rule

**Status** active

**Who** An agent default for the iOS build the maintainer requested.

**When** 2026-12-15

**What** Wasmtime targets the Pulley interpreter on iOS, without signal-based traps. A local `portmapper` 0.19 package re-exports 0.20 for Wyrmyon.

**Why** iOS does not let an app generate machine code at run time. The older `portmapper` uses network interfaces that do not compile for iOS, and iroh already links the newer one.

**Where** `windows/plugin-host/src/lib.rs#pulley64` `windows/compat/portmapper/**` `windows/Cargo.toml#portmapper` `windows/plugin-host/Cargo.toml`

**Tests** `windows/plugin-host/tests/**` covers the shared host code with the native compiler. Nothing runs automatically on iOS.

**Evidence** 72e9789 and feb8a78 (2026-12-15), PR #134.

**Revisit** When Wyrmyon asks for `portmapper` 0.20, remove the local package.
