# Open tasks

Known work that has yet to start.

## Protected playback with the HLS decoder

Video that Widevine only returns as decoded frames passes through `windows/core/src/relay/`.
The following issues remain for HLS.

- [ ] **Audio gap before a discontinuity.** Broadpeak sometimes shortens the last audio segment before
  `EXT-X-DISCONTINUITY`. On November 30, RMC Découverte sent 5.55 s instead of 5.76 s, leaving a 213 ms
  gap in the audio alone. Timestamps remain correct, but mpv skips the gap (“Invalid audio PTS”).
  The audio drifts by 200 ms and recovers to within 10 ms in three seconds. Fill the gap with silent
  AAC frames for the stream's audio configuration. About half a day.
- [ ] **Adaptive bitrate.** The relay sticks to one variant under the height limit. On a slow connection
  playback stalls. A size change resets the decoder and restarts the stream in mpv, causing a brief
  interruption. Dropping one variant after several consecutive stalls would take about half a day.
  A full implementation with throughput measurement would take one to two days.
- [ ] **Low-latency HLS.** Support partial segments (`EXT-X-PART`, `EXT-X-PRELOAD-HINT`) and blocking
  playlist reloads once a channel needs them on desktop. One to two days.

## Protected playback in the relay and helper

- [ ] **Absolute URLs in a `SegmentList`.** `windows/core/src/relay/dash.rs` rewrites absolute URLs only
  in a `SegmentTemplate`. An absolute `SegmentURL@media` or `Initialization@sourceURL` sends the player
  directly to the CDN for an encrypted segment and playback fails. Give each a relay resource as for
  `sidx` segments. About half a day.
- [ ] **Key loss during decrypt-only playback.** The relay removes representations only at startup.
  If key rotation or license renewal later removes the key for the current representation, segment
  requests return 502 and mpv stops. Remove that representation from the live manifest or serve a
  lower one as the decoder path does. About half a day.
- [ ] **Cancelable helper calls.** `Helper::call` in `windows/drm/src/client.rs` writes each frame in three
  parts under the stdin lock in the caller's future. Dropping that future midway through a `timeout` or
  `select!` would truncate the frame and lose the helper. No current caller does this. Send complete
  frames over a channel to a writer task and remove the entry from `pending` when the caller leaves.
  A few hours.

## Sources

- [ ] **Every live channel on Android.** Movies and series stay in Rust there and reach the interface by pages. Live
  channels and the guide still cross whole, so the small channel list stays on by default and Search on a TV misses
  the channels and programs it hides. Keep both in `windows/src-tauri/src/titles.rs`, then remove the setting.
- [ ] **Addresses used as identifiers.** In an M3U playlist a channel's ID is its stream address
  (`windows/core/src/m3u.rs`), and a plugin may use a media address as the ID of a movie or episode.
  Favorites, recent channels, reminders and saved positions keep these IDs in the WebView preferences,
  so a token or password in the address is stored there, and a renewed one loses the entry. Give each
  item a local ID without a secret, keep the mapping in encrypted storage, and migrate preferences and
  backups together.

## Testing

- [x] Measure lines in the Linux Rust workspace and TypeScript/Svelte app. Enforce separate
  [initial floors](brain/architecture/testing.md#coverage) in CI.
- [ ] Extend coverage to the other native targets, standalone Wasm projects and the site. Separate
  inline Rust test code from production lines. Add tests and raise the floors to 98%, excluding only
  test infrastructure.
