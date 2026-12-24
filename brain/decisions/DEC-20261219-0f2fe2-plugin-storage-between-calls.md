# DEC-20261219-0f2fe2 Plugins keep state in bounded per-plugin storage

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-storage branch.

**When** 2026-11-20

**What** The storage interface keeps text values per plugin ID, optionally with an expiry, and on disk when persisted, in plugin-data/<id>.json. Keys are at most 256 bytes, values 1 MiB and each plugin 16 MiB. Disk calls run off the async workers, and an unreadable file is set aside.

**Why** Every call starts from a fresh instance, so nothing survived between calls: not a sign-in token nor the state a filter follows.

**Where** `windows/plugin-host/src/storage.rs#MAX_TOTAL`

**Tests** Unit tests in `windows/plugin-host/src/storage.rs`.

**Evidence** 590b0fd (2026-11-20) "Plugins: storage from one call to the next" gives the reason and limits. 8e29738 (2026-11-21) moved disk work off the async tasks.

**Revisit** If plugins need binary values or larger quotas.
