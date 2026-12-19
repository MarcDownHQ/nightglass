# DEC-20261219-9749c5 CENC segments are decrypted in place without moving offsets

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-26

**What** nightglass-drm reads CENC boxes, pssh and sidx, decrypts cenc and cbcs samples in one round trip per segment, rewrites them in place in mdat, turns senc, saiz, saio, seig, sinf and pssh into free boxes, and restores the original format from frma. A Cdm trait covers the helper and a software Clear Key implementation.

**Why** Keeping every offset unchanged lets the clear segment keep its original index and byte ranges, so manifests and range requests still point at the right bytes.

**Where** `windows/drm/src/cenc.rs` `windows/drm/src/mp4.rs` `windows/drm/src/pssh.rs` `windows/drm/src/testing.rs`

**Tests** Unit tests in `windows/drm/src/cenc.rs`, `windows/drm/src/mp4.rs` and `windows/drm/src/pssh.rs` use NIST SP 800-38A vectors and synthetic segments built box by box, including key rotation.

**Evidence** a591084 (2026-11-26) "MP4: reading CENC boxes, pssh and sidx" and 496a721 (2026-11-26) "Decryption: segments made clear in cenc and cbcs, protection boxes neutralized".

**Revisit** If a container format needs boxes removed rather than neutralized.
