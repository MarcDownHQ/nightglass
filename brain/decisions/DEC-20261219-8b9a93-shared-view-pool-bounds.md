# DEC-20261219-8b9a93 A shared view's pool holds a minute and at most 128 MiB

**Kind** Rule

**Status** active

**Who** The maintainer, on the sync branches.

**When** 2026-12-11

**What** A relayed view the provider lets people share keeps its last 60 seconds of segments, dated on the broadcaster's clock, up to 128 MiB, skipping any segment over 32 MiB. Only clear http or https playbacks without separate tracks are poolable, and keyed or multi-rendition playlists stay out. A pool nobody fetched from for a minute is emptied.

**Why** Repair and restream need recent segments, but the relay must not hold unbounded media or any protected stream.

**Where** `windows/core/src/relay/pool.rs#WINDOW_MS` `windows/core/src/relay/pool.rs#poolable` `windows/core/src/relay.rs#POOL_IDLE`

**Tests** Unit tests in `windows/core/src/relay/pool.rs`.

**Evidence** 2c3e79a (2026-12-11) kept a shared view's last minute and excluded protected, decoded, keyed and separate-track streams. 3f50129 (2026-12-11) excluded streams with renditions of their own. 4e15d26 (2026-12-11) emptied unplayed pools. DEC-20261219-9656c5 covers when media may be shared at all.

**Revisit** If sessions need longer rewind for repair, or memory on small devices is too tight.
