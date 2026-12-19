# DEC-20261219-2d7bee Shared progressive MPEG-TS is pooled as chunks

**Kind** Rule

**Status** active

**Who** The maintainer, on the sync/slice-3 branch.

**When** 2026-12-11

**What** A shared view opened as one MPEG-TS stream is cut into chunks as the player reads it, kept in the view's pool and used to set the stream's clock, so restream and repair treat them like HLS segments. While watching together, a live stream whose server stops carries on from the pool, asking the group for missing chunks, while the relay reopens the source.

**Why** Many IPTV services serve live channels as one continuous MPEG-TS response rather than HLS, and those viewers should get the same sharing and repair.

**Where** `windows/core/src/relay/progressive.rs#REOPEN_MAX` `windows/core/src/relay/mpegts.rs` `windows/core/src/relay/test_support.rs`

**Tests** Unit tests in `windows/core/src/relay/progressive.rs` and `windows/core/src/relay/mpegts.rs` use the shared TS fixture.

**Evidence** 6cdefba (2026-12-11) added chunked progressive pooling. 4f79e15 (2026-12-11) moved MPEG-TS reading into its module and bd3ec01 (2026-12-11) shared the TS fixture. 61bf0a9 and a5d3bab (2026-12-11) resumed a stopped stream from the byte it stopped at.

**Revisit** If progressive streams can be matched across peers without chunk fingerprints.
