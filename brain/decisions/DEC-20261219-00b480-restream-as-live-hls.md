# DEC-20261219-00b480 A view passed on to a follower plays as live HLS on loopback

**Kind** Rule

**Status** active

**Who** The maintainer, on the sync/slice-1 branch.

**When** 2026-12-11

**What** A follower's relay serves segments that came from the host's pool as a live playlist on 127.0.0.1, each dated on the broadcaster's clock. It starts 20 seconds behind the newest chunk the host keeps, waits a few seconds for a missing earlier segment, and asks for at most 32 chunks at once.

**Why** Dating segments on the broadcaster's clock lets the player's clock and sync positions behave as for the follower's own streams. Starting behind the newest chunk leaves room to fill gaps.

**Where** `windows/core/src/relay/restream.rs#GAP_WAIT` `windows/sync/src/session/restream.rs#RESTREAM_FROM`

**Tests** Unit tests in `windows/core/src/relay/restream.rs`. `windows/sync/tests/session.rs` covers restream messages.

**Evidence** 4fcb0cb (2026-12-11) "a view passed on plays as a live HLS stream". 8a9d404 (2026-12-11) added the restream messages. 20c21a5 (2026-12-11) moved the follower's restream side into its own module.

**Revisit** If followers need to restream protected or separate-track content, which the sharing rules currently forbid.
