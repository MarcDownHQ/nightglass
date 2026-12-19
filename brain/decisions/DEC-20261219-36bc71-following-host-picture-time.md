# DEC-20261219-36bc71 Followers correct toward the host's picture time by seeking or speed

**Kind** Rule

**Status** active

**Who** The maintainer, on the stream-sync branch.

**When** 2026-12-08

**What** A follower estimates the host clock from the quickest of its last eight ping round trips. Beyond two seconds it seeks; beyond 80 ms it plays at 0.97 or 1.03 speed until within 30 ms. Its own player events are read the same way on desktop and Media3, and a jump of more than a second beyond elapsed time counts as a seek or a skip in the stream.

**Why** Small speed changes are less disruptive than repeated seeks, and the quickest round trip gives the least skewed offset. Recognizing local jumps lets the guest's own actions suspend following.

**Where** `windows/sync/src/follow.rs#SEEK_BEYOND` `windows/sync/src/clock.rs#ClockSync` `windows/sync/src/local.rs#JUMP`

**Tests** Unit tests in `windows/sync/src/follow.rs`, `windows/sync/src/clock.rs` and `windows/sync/src/local.rs`. `windows/sync/tests/session.rs` covers followers keeping to the host.

**Evidence** f1f4e09 (2026-12-08) "the nightglass-sync crate, messages, host clock seen from a guest, following the host's position by jump or speed, and reading player events". The thresholds are code constants with no recorded derivation.

**Revisit** If players expose finer rate control or a shared clock.
