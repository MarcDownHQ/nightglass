# DEC-20261224-c30f60 iOS plays with AVPlayer and resolves every stream in Rust

**Kind** Rule

**Status** active

**Who** An agent default for the iOS build the maintainer requested.

**When** 2026-12-15

**What** AVPlayer draws under the web view and emits the same `mpv` events as the other players. Every channel is resolved in Rust. The relay serves plain HTTP streams and streams that need provider headers. Xtream channels and catch-up ask the panel for HLS, because AVPlayer cannot open raw transport streams. The relay binds the same port again when its listener fails for good, on iOS only. Web pages may load plain HTTP images. Streams with separate audio or subtitle files and Widevine are refused, and recording, multi-view and picture in picture are unavailable.

**Why** AVPlayer has no public way to add request headers, and App Transport Security blocks plain HTTP. The local relay covers both and keeps provider headers out of the page. Apple supports FairPlay, not Widevine. iOS can take a listening socket back from a suspended app, and the addresses already given to the player must keep working. Many catalogues link plain HTTP posters.

**Where** `windows/src-tauri/ios/Sources/Player.swift` `windows/src-tauri/ios/Package.swift` `windows/src-tauri/ios/Package.resolved` `windows/src-tauri/src/lib.rs#needs_proxy` `windows/src/lib/store.svelte.ts#playback` `windows/core/src/xtream.rs#LIVE_FORMAT` `windows/core/src/relay.rs#LISTENER_RECLAIMED` `windows/src-tauri/Info.ios.plist` `windows/src/lib/errors.ts` `windows/src-tauri/build.rs` `windows/src-tauri/src/sync.rs`

**Tests** `windows/src/lib/iosPlayback.test.ts` checks that direct channels are resolved in Rust. `windows/src/lib/errors.test.ts` checks that player errors are translated. `windows/core/src/relay.rs` binds a lost listener again. Simulators cannot prove that suspension behaves the same on a device.

**Evidence** 40561ed and dba877c (2026-12-15), PR #134.

**Revisit** When a provider offers FairPlay, or if panels without HLS need another player.
