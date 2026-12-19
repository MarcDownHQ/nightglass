# DEC-20261219-764412 A loopback relay fetches streams the player cannot open itself

**Kind** ADR

**Status** active

**Who** The maintainer, on the plugin-streams branch.

**When** 2026-11-19

**What** A playback can ask for a relay. The player then opens an address on 127.0.0.1 and the app fetches the stream with the playback's headers, a browser handshake or the provider's filter. HLS playlists are rewritten so every playlist, segment and key comes back through the relay. A session idle for six hours is forgotten.

**Why** Some servers refuse the player's own client, and some provider responses must be transformed before the player can read them. Serving them on loopback leaves the native players unchanged.

**Where** `windows/core/src/relay.rs#RelayServer` `windows/core/src/relay.rs#IDLE`

**Tests** Unit tests in `windows/core/src/relay.rs`.

**Evidence** 7b6e6f9 (2026-11-19) "Relay: the app fetches the stream for the player" introduced the relay, its HLS rewriting and the six-hour expiry.

**Revisit** If the native players gain a way to supply the handshake or transformation themselves.

**Alternatives** Passing headers to mpv and Media3 directly, which cannot reproduce a browser TLS handshake or a provider filter.

**Consequences** Protected, shared and restreamed playback later built on this relay, and a relay URL by itself grants nothing about sharing.
