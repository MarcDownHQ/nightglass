# DEC-20261223-98224b Android detects H.264 pictures only in transport streams without delimiters

**Kind** Rule

**Status** active

**Who** A viewer reported a live channel that showed its first pictures and froze. The cause on that channel is not confirmed. This one was found while reproducing the symptom.

**When** 2026-12-23

**What** Before Media3 reads a transport stream over HTTP, the app looks at its program table and first H.264 pictures. Media3 detects picture boundaries itself only when three pictures carry no access unit delimiter. A stream without H.264 is not examined further.

**Why** `FLAG_DETECT_ACCESS_UNITS` was set for every stream since the Android port, with no recorded reason. In a stream that has delimiters, Media3 then cuts each picture in two. A hardware decoder that does not accept this stops after a few pictures while the sound goes on. Dropping the flag altogether would leave streams without delimiters with no picture. HLS does not go through these extractors.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/TsExtractors.kt#lacksDelimiters` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/TsExtractors.kt#TsExtractors`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/TsExtractorsTest.kt` covers streams with and without delimiters, joining mid-stream, audio only and broken data.

**Evidence** Android TV 14 emulator, one 720p H.264 stream and its hardware decoder: with the flag, the decoder took about 20 inputs, returned about 10 pictures and stopped every time. Without it, playback went on. The software decoder accepted both.

**Revisit** If a Media3 update stops cutting pictures at both the delimiter and the first slice, or a channel plays sound without a picture.
