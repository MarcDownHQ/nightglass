# DEC-20261223-0decf6 A frozen picture on Android reopens the video decoder

**Kind** Rule

**Status** active

**Who** A viewer reported a live channel that showed its first pictures and froze. The thresholds are implementation defaults.

**When** 2026-12-23

**What** When playback goes on for 4 seconds without a new picture, the Android player reopens the stream with a new decoder, at the same position for a film and at the live edge for a channel. If the picture freezes again, it reopens once more with that decoder tried last. It then stops trying for that stream. The next stream starts with the usual decoder again. A video out of sight is not watched: some boxes have no decoder for it.

**Why** A decoder that hangs raises neither an error nor buffering while the sound goes on, so nothing recovered. Media3 only falls back to another decoder when one fails to start. A second try with the same decoder comes first because a software decoder can be too slow for the picture on a small box. The limit keeps a stream that sends a picture only every few seconds from reopening forever.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#reopenPicture` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Standstill.kt#Standstill`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/StandstillTest.kt` covers the detection. Reopening has no automated check.

**Evidence** Android TV 14 emulator with a stream that hangs its hardware decoder: reopened after 4 and 9 seconds, then the software decoder played on. Resuming a film at its position was not exercised, because no seekable file hung that decoder.

**Revisit** If a box hangs on every stream, remember its decoder for longer than one stream.
