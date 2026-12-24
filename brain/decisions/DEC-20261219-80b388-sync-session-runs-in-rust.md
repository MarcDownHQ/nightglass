# DEC-20261219-80b388 The watch-together session runs in the native app

**Kind** ADR

**Status** active

**Who** The maintainer, on the stream-sync and sync branches.

**When** 2026-12-08

**What** The session runs in Rust, fed by the players' `mpv` and `tile` events. The page only says what each player shows and when the viewer takes it back, and listens for `sync` events. Shared views reach followers through the relay's pools.

**Why** unknown: the commits describe the split without a reason. The code shows that player events and relay pools are already native, and the session uses them directly on both mpv and Media3.

**Where** `windows/src-tauri/src/sync.rs#setup` `windows/src-tauri/src/sync.rs#sync_views`

**Tests** Unit tests in `windows/src-tauri/src/sync.rs`, `windows/sync/tests/session.rs` and `windows/src/lib/sync.test.ts`.

**Evidence** d6b5e39 (2026-12-08) added the `sync_*` commands and event, fed by the main player. 614afe4 (2026-12-09) shared multi-view tile by tile. d8d1e5b and e4c645d (2026-12-11) let a follower watch a view through the host and recorded what players opened apart from sync.

**Revisit** If the page needs to run sessions without the native players.

**Alternatives** None recorded in the history. Running the session in the page would put it beside the UI state.

**Consequences** After a page reload the page reads the running session back with `sync_status`, and player event changes must keep the session's inputs intact.
