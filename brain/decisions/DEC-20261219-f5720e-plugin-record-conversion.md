# DEC-20261219-f5720e Plugin records are converted leniently and prompts are bounded

**Kind** Rule

**Status** active

**Who** The maintainer, on the wasm-plugins and contract-0.4 branches.

**When** 2026-11-18

**What** Converting WIT records to core models drops an entry with an unreadable stream address instead of failing the whole catalogue. A sign-in prompt's retry interval is clamped between 2 seconds and one hour.

**Why** One malformed entry should not hide a plugin's whole catalogue. A prompt retried too fast loops, and one past an hour exceeds the browser's timer range.

**Where** `windows/plugin-host/src/convert.rs#RETRY_IN`

**Tests** Unit tests in `windows/plugin-host/src/convert.rs`.

**Evidence** bf30617 (2026-11-18) introduced the conversions with dropped entries. 5353a39 (2026-11-24) clamped retry-in between 2 s and 1 h.

**Revisit** If plugins need to report per-entry errors to the viewer.
