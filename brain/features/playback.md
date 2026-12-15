# Playback

## From a selection to a picture

1. `store.tune` records the selection. `startLive` checks whether the request is still wanted after
   asynchronous work. If the viewer zaps twice or dismisses a sign-in prompt, a late result must
   leave the newer selection alone.
2. A channel can supply a URL and headers directly. For short-lived links or sharing, `playback`
   calls `stream_url`. Rust asks the provider and prepares the input, using a local relay when needed.
   Catch-up, films and episodes have separate commands. Each returns data for the same player.
3. `player.svelte.ts` drives native playback and listens for properties, restarts and end events.
   Live streams can reconnect or try another variant. On-demand progress belongs to the library,
   which uses 92% as the watched threshold and keeps the information needed to resume.
4. Desktop uses libmpv. Android's Kotlin plugin drives Media3 and emits compatible player events.
   On iOS, AVPlayer draws under the web view. The Rust relay handles HTTP sources and requests
   with provider headers. The player rejects Widevine streams.
   Protected content uses the desktop helper or Android MediaDrm. It never enters a shared
   [segment pool](sync.md).

## Moving playback between devices

[Pair both devices](../../windows/README.md#move-playback-between-devices) on the local network.
Rust handles mDNS discovery and the authenticated QUIC connection. Paired devices exchange a title
and fingerprints for matching. Each device uses its own credentials and stream URL.

1. The receiver confirms the move and checks for a unique local match before asking the sender
   to stop. If the match fails, playback continues on the sender.
2. Only one receiver can claim an offer. `player.releaseForMove` cancels reconnects, reports progress
   and waits for `stop_for_move` to confirm native shutdown. The sender waits out the source's
   reconnect delay (three seconds by default) and checks that playback has not changed.
3. Only a `stopped` reply matching the session, offer token and request can trigger playback.
   Resolving a stream URL earlier could consume a second provider connection. Test stale replies,
   competing receivers and shutdown failures when changing either side.

## When video and controls disagree

Native video sits behind the WebView. The `videoHole` action measures an element. It sends its full
rectangle in device pixels to `video_place` and exposes just the visible part through the backdrop.
If video bleeds under a header, check clipping. If it is displaced on a scaled display, compare the
native placement and pixel ratio. After moving between windows, placement must be sent again.

Desktop PiP has a separate WebView. Its entry point loads `PipView` alone because starting another
copy of the main player would stop playback. Desktop multi-view stops the main player and uses one
mpv instance per tile. The grid can rearrange tiles while each keeps its own identity, tracks and
reconnect state. Verify which tile is audible after a swap, a reconnect and a return to single view.

## Sources

- [Discovery and pairing](../../windows/src-tauri/src/nearby.rs), [handoff](../../windows/src/lib/nearby.svelte.ts),
  [matching and claims](../../windows/src/lib/handoff.ts), [transfer tests](../../windows/src/lib/nearby.test.ts),
  [matching tests](../../windows/src/lib/handoff.test.ts)
- [Tuning and VOD](../../windows/src/lib/store.svelte.ts), [prompts](../../windows/src/lib/playPrompt.svelte.ts),
  [player](../../windows/src/lib/player.svelte.ts), [progress](../../windows/src/lib/library.svelte.ts)
- [Native commands](../../windows/src-tauri/src/lib.rs), [relay](../../windows/core/src/relay.rs),
  [desktop](../../windows/src-tauri/src/mpv.rs), [iOS](../../windows/src-tauri/ios/Sources/Player.swift), [Android](../../windows/src-tauri/gen/android/app/src/main/java/com/marcdownhq/nightglass/PlayerPlugin.kt)
- [Placement](../../windows/src/lib/video.svelte.ts), [PiP startup](../../windows/src/main.ts),
  [tile state](../../windows/src/lib/tilesState.svelte.ts), [native tiles](../../windows/src-tauri/src/tiles.rs)
