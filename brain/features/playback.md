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
   Protected content uses the desktop helper or Android MediaDrm. It never enters a shared
   [segment pool](sync.md).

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

- [Tuning and VOD](../../windows/src/lib/store.svelte.ts), [prompts](../../windows/src/lib/playPrompt.svelte.ts),
  [player](../../windows/src/lib/player.svelte.ts), [progress](../../windows/src/lib/library.svelte.ts)
- [Native commands](../../windows/src-tauri/src/lib.rs), [relay](../../windows/core/src/relay.rs),
  [desktop](../../windows/src-tauri/src/mpv.rs), [Android](../../windows/src-tauri/gen/android/app/src/main/java/com/marcdownhq/nightglass/PlayerPlugin.kt)
- [Placement](../../windows/src/lib/video.svelte.ts), [PiP startup](../../windows/src/main.ts),
  [tile state](../../windows/src/lib/tilesState.svelte.ts), [native tiles](../../windows/src-tauri/src/tiles.rs)
