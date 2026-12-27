# Watch together

The host gives guests a code. `wyrmyon-link` handles pairing and transport. Each guest connects
to the host. `sync.svelte.ts` interprets the session state for the UI, the Tauri bridge connects it
to player events, and the Rust `sync` crate decides how to follow the host.

## Matching and timing

- A guest first looks for the same provider ID and channel ID in its own sources. A display name
  or EPG match alone is insufficient. A missing channel can be retried after a catalogue loads.
- A view identifies a player (`main` or a tile). A grid lists views in display order. A device
  showing only one follows the host's audible view.
- Positions are picture times on the broadcaster's clock, in milliseconds. Players can have
  different buffer starts. The guest estimates the host clock offset, seeks for large gaps within
  reach and adjusts speed for smaller ones. Without a usable time it must wait.
- A guest's own pause, seek or channel change suspends following while the session stays connected.
  A choice still opening holds back the host's changes, including one that was already opening. If it
  plays, the guest leaves the sync. If not, the guest opens what the host shows by then.
  What the app opens for the host carries `wanted`, which tells it from a choice and closes its
  sign-in once the host moves on. `sync.failing` covers a host channel refused while another plays,
  and `sync.refusal` gives the reason.
  Automatic recovery must preserve this distinction. Resync returns control to the host.

## When media moves between peers

**Via host** is opt-in. The host can supply an eligible live view a guest cannot open locally.
**Repair** also works during a session with restreaming turned off. When a segment fails or will
arrive late, the relay races the upstream fetch against a request through the host. Matching
fingerprints help prevent mixing different encodings. The first complete response wins.

Both paths depend on the relay pool. `stream_url` checks sharing intent, `poolable` and the provider's
decision. The relay checks eligibility again and inspects playlists. Protected playback, separate
tracks, encrypted HLS and streams vetoed by the provider stay out. The pool keeps at most a minute
and 128 MiB per view. A progressive stream already playing when the session starts must begin
producing shareable chunks at that point if eligible. A relay URL alone says nothing about permission to share.

A channel played via host lives at a local address that closes with the session, when the host stops
passing it on and when the view changes channel. `Sync.relay` therefore gives the current address for each
opening, reconnection and Retry, or refuses. When the session ends, the UI empties the player or tile showing it.

The page numbers each session it starts, and every status carries that number. One already on its way when a session
stops, or a join is canceled, is ignored even if it arrives after the native side has stopped. The native side checks
that a session was not given up while it was set up. The next one starts once `sync_stop` has answered.

A channel already playing when hosting starts is opened again to be shared, unless the viewer stopped the
session, chose something else or began recording meanwhile. It plays on until its shared stream is found.

Review protocol changes on both sides. JSON control messages and binary chunks use separate framing.
A change an old peer could misinterpret needs a new application offer.

## Sources

- [Channel matching](../../windows/src/lib/sync.ts), [UI session](../../windows/src/lib/sync.svelte.ts), [its tests](../../windows/src/lib/syncSession.test.ts),
  [bridge](../../windows/src-tauri/src/sync.rs), [sharing decision](../../windows/src-tauri/src/lib.rs)
- [Protocol](../../windows/sync/src/protocol.rs), [framing](../../windows/sync/src/chunk.rs),
  [session](../../windows/sync/src/session.rs), [corrections](../../windows/sync/src/follow.rs)
- [Progressive relay and tests](../../windows/core/src/relay/progressive.rs)
- [Pool](../../windows/core/src/relay/pool.rs), [repair](../../windows/core/src/relay/repair.rs),
  [cooperation](../../windows/sync/src/session/coop.rs), [session tests](../../windows/sync/tests/session.rs)
