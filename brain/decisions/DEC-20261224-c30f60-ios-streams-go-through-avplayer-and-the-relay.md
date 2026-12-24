# DEC-20261224-c30f60 iOS plays with AVPlayer and resolves every stream in Rust

**Kind** Rule

**Status** active

**Who** An agent default for the iOS build the maintainer requested.

**When** 2026-12-15

**What** AVPlayer draws under the web view and emits the same `mpv` events as the other players. Every channel is resolved in Rust. The relay serves plain HTTP streams and streams that need provider headers. Widevine is refused, and recording, multi-view and picture in picture are unavailable.

**Why** AVPlayer has no public way to add request headers, and App Transport Security blocks plain HTTP. The local relay covers both and keeps provider headers out of the page. Apple supports FairPlay, not Widevine.

**Where** `windows/src-tauri/ios/Sources/Player.swift` `windows/src-tauri/ios/Package.swift` `windows/src-tauri/ios/Package.resolved` `windows/src-tauri/src/lib.rs#needs_proxy` `windows/src/lib/store.svelte.ts#playback`

**Tests** `windows/src/lib/iosPlayback.test.ts` checks that direct channels are resolved in Rust.

**Evidence** 40561ed and dba877c (2026-12-15), PR #134.

**Revisit** When a provider offers FairPlay, or if raw transport streams need another player.
