# DEC-20261219-a3e566 Video that Widevine releases only decoded goes through its decoder

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-29

**What** When the probe shows a video key only decrypts inside the CDM's decoder, the relay pulls DASH or HLS fMP4 itself, picks one quality up to 1080p full screen or 720p or 540p in a tile, decodes video on the CPU in the CDM, returns frames through shared memory, and muxes them with decrypted audio into an in-memory Matroska stream that mpv reads through nightglass-cdm:// callbacks. Shared memory is never a file on disk. H.264 High 10 and other unsupported profiles are refused at startup.

**Why** Google's desktop module returns kNoKey for such video even with software crypto, so decrypt-only playback fails. Frames are too large for the helper pipe and must stay off disk.

**Where** `windows/core/src/relay/decoded.rs#height_cap` `windows/core/src/relay/matroska.rs` `windows/core/src/relay/pull.rs` `windows/core/src/relay/pull_hls.rs` `windows/drm/src/decode.rs` `windows/drm/src/shm.rs`

**Tests** `windows/core/tests/widevine_decoded.rs` uses a substitute CDM and, with NIGHTGLASS_WIDEVINE_CDM and NIGHTGLASS_NETWORK_TESTS, the real module. `windows/cdm-helper/tests/widevine.rs` decodes the clips in `windows/cdm-helper/tests/data/*.mp4`.

**Evidence** 3c3d358 and ec496b4 (2026-11-29) added the decoder protocol and shared memory. 9277178 (2026-11-29) routed decode-only video through it. 4a3c17d (2026-11-30) added HLS. 8a491a8 (2026-11-30) found that module 4.10.3112.0 renders VP9 profile 2 and AV1 in 10 bits but not H.264 High 10.

**Revisit** If Google's desktop module starts releasing such keys for decryption only, or GPU decoding becomes possible.
