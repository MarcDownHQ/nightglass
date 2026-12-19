# DEC-20261219-ca2c5e Protected playback takes its own relay path

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-contract and widevine-cdm branches.

**When** 2026-11-26

**What** A playback carrying drm never goes through the ordinary relay. The Decryptor seam hands it to the protected relay, which obtains the licence through the provider, strips DASH ContentProtection and HLS DRM key tags, serves decrypted segments on loopback and refuses MPEG-TS SAMPLE-AES by name. A protected session idle for two minutes releases its helper.

**Why** Mixing protected and clear paths would risk serving decrypted media where clear streams may be shared. Each helper holds a CDM instance, so idle ones must not accumulate.

**Where** `windows/core/src/decrypt.rs#Decryptor` `windows/core/src/relay/protected.rs` `windows/core/src/relay/dash.rs` `windows/core/src/relay/hls.rs` `windows/core/src/xml.rs` `windows/core/src/relay.rs#PROTECTED_IDLE`

**Tests** Unit tests in `windows/core/src/relay/protected.rs`, `windows/core/src/relay/dash.rs` and `windows/core/src/relay/hls.rs`. `windows/core/tests/protected_streams.rs` passes public Axinom vectors through the relay when NIGHTGLASS_NETWORK_TESTS is set.

**Evidence** 6b34340 (2026-11-26) took protected playback off the ordinary relay. cdc1c52 (2026-11-26) added DASH and 86d08b6 (2026-11-26) HLS fMP4. d51ec5a (2026-11-30) released helpers after two idle minutes.

**Revisit** When the decoder path or a guest fallback changes how protected sessions are hosted.
