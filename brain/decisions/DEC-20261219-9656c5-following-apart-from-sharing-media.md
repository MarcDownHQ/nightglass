# DEC-20261219-9656c5 Following a host is separate from sharing media

**Kind** ADR

**Status** active

**Who** The maintainer, on the stream-sync and sync branches.

**When** 2026-12-11

**What** A guest first matches the host's channel in its own sources and follows picture timestamps. Repairing missing segments and restreaming to a guest without the channel are separate steps with their own eligibility checks, and restreaming is opt-in.

**Why** Two viewers may reach the same channel through different URLs, buffers or encodings. Sending media needs proof that both sides play the same content and that the stream may be shared at all.

**Where** `windows/src/lib/sync.ts#findChannel` `windows/sync/src/session/coop.rs` `windows/core/src/relay/repair.rs` `windows/src/lib/sync.svelte.ts`

**Tests** `windows/sync/tests/session.rs` and `windows/src/lib/sync.test.ts`

**Evidence** f1f4e09 (2026-12-08) started following by timestamps. 8a9d404 (2026-12-11) added restream messages and cf8c89b (2026-12-11) limited repair to peers whose chunk fingerprints match. Moved from the former brain/decisions.md entry "Separate following from sharing media".

**Revisit** If peers gain another way to prove they hold the same content.

**Alternatives** Always relaying the host's stream to every guest.

**Consequences** Protected or provider-vetoed media never reaches a shared pool, and each sharing path keeps its own checks.
