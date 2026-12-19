# DEC-20261219-0c2cc2 Nearby devices pair once and exchange only playback references

**Kind** ADR

**Status** active

**Who** The maintainer, on the ux-handoff branch.

**When** 2026-12-14

**What** Devices discover each other over mDNS as `_nightglass._udp`, advertising only an endpoint public key. After both screens confirm the same six-digit code, they exchange playback references over an authenticated, relay-free QUIC connection, with at most 16 peers and 4 KiB messages. macOS declares local network use and the Bonjour service, and Android holds a multicast lock while it discovers.

**Why** Each device plays with its own sources, credentials and stream URL, so only a title and fingerprints need to travel. The code states that discovery carries nothing but the public key. The commits give no reason for the transport beyond that.

**Where** `windows/src-tauri/src/nearby.rs#SERVICE` `windows/src-tauri/src/nearby.rs#ALPN` `windows/src-tauri/Info.plist` `windows/src-tauri/src/android.rs#multicast` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml#CHANGE_WIFI_MULTICAST_STATE`

**Tests** direct_endpoints_share_comparison_and_exchange_ordered_packets in `windows/src-tauri/src/nearby.rs`, `windows/src/lib/nearby.test.ts` and `windows/src/lib/handoff.test.ts`.

**Evidence** 3c80c3f (2026-12-14) "Move playback between nearby devices". 33720c3 (2026-12-14) verified stream shutdown before the receiver plays.

**Revisit** If devices must hand off across networks, which would need a relay.

**Alternatives** None recorded in the history. Sending the stream or the source credentials would avoid the receiver's own source.

**Consequences** The receiver needs its own matching source and sign-in, and a decoded desktop stream cannot move because its shutdown cannot be confirmed.
