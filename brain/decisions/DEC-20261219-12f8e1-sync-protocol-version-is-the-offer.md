# DEC-20261219-12f8e1 The sync protocol version is the connection's application offer

**Kind** ADR

**Status** active

**Who** The maintainer, on the sync/slice-1 branch.

**When** 2026-12-11

**What** Sync control messages are JSON whose version is the application offer, now nightglass-sync-v2. A change an older peer would misread needs a new offer, so an older peer is refused as another app. Chunk bodies never travel on the control channel: each goes on its own QUIC stream with a small big-endian header, at most 32 MiB.

**Why** Rejecting at the offer avoids two app versions misreading each other's messages mid-session. Separate framing keeps large media chunks from delaying position updates.

**Where** `windows/sync/src/protocol.rs#Message` `windows/sync/src/chunk.rs#CHUNK_MAX` `windows/sync/src/session.rs#APP`

**Tests** Unit tests in `windows/sync/src/protocol.rs` and `windows/sync/src/chunk.rs`. `windows/sync/tests/session.rs` checks that a v1 peer is another app.

**Evidence** 8a9d404 (2026-12-11) "protocol v2, restream messages and chunk streams" moved the offer to nightglass-sync-v2 so a v1 peer is refused, and gave chunk bodies their own framing.

**Revisit** When a change can be made backward compatible, or peers need to negotiate optional features.

**Alternatives** A version field inside each message with tolerant parsing.

**Consequences** Every protocol change is reviewed on both sides, and guests on an older release cannot join a newer host.
