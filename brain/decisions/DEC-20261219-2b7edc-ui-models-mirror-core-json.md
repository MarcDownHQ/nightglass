# DEC-20261219-2b7edc UI models mirror the core's JSON by hand

**Kind** Rule

**Status** active

**Who** Guillaume Marchand wrote them with the Windows port. Later command changes updated them in the same commits.

**When** 2026-11-06

**What** models.ts declares by hand the JSON shapes that nightglass-core and the Tauri commands serialize, including optional fields added by later contracts. A change to a Rust model or command result changes this file in the same branch.

**Why** The file's first line names core/src/models.rs as its source, and AGENTS.md asks to match serialized Rust models to their TypeScript consumers. unknown: no commit says why the types are written by hand rather than generated.

**Where** `windows/src/lib/models.ts#Playback` `windows/src/lib/models.ts#epgKey` `windows/core/src/models.rs`

**Tests** No automated check compares the two sides. `windows/src/lib/catalogRefresh.test.ts` and the other store tests build these shapes by hand.

**Evidence** d8b948b (2026-11-06) created the file with the Windows port, keeping the same source JSON as macOS. It has changed in 27 commits since, usually beside the Rust model.

**Revisit** If drift between the two sides causes a bug, generate the types from Rust instead.
