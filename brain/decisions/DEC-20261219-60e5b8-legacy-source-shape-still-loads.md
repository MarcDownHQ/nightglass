# DEC-20261219-60e5b8 Sources saved in the old kind shape still load

**Kind** Rule

**Status** active

**Who** The maintainer, on the provider-registry branch.

**When** 2026-11-18

**What** A source is stored as a provider ID and its configuration. A source saved before that, as a kind map such as {"kind": {"xtream": {...}}}, deserializes into the same provider and settings.

**Why** Encrypted source files and export files written by earlier versions must keep working after the move to a provider registry.

**Where** `windows/core/src/models.rs#StoredSource`

**Tests** Unit tests in `windows/core/src/models.rs`.

**Evidence** 943793b (2026-11-18) "Sources: a provider and its settings instead of an enumeration" states that earlier sources.bin and export files are read as they are.

**Revisit** When no supported release can still hold sources in the old shape.
