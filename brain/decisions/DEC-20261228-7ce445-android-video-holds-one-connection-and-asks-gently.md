# DEC-20261228-7ce445 An Android video holds one connection and does not insist when refused

**Kind** Rule

**Status** active

**Who** A viewer whose account allows one connection was cut off on Android TV only, never on a computer. The agent chose the mechanism and the delays.

**When** 2026-12-28

**What** The next video waits up to 3 seconds for the previous one to close its connections. When a file or an endless stream answers 401, 403, 429, 458 or 509, the same part is asked for once more after 2 seconds, then playback fails. Since 2026-12-30 this needs [a connection just closed](DEC-20261230-00d1ba-a-refused-source-waits-for-the-viewer.md). Playlists with segments keep Media3's own retries.

**Why** Media3 opened the next video before it closed the previous one. To start an MKV it opens the beginning, the index at the end, then the beginning again. When a server still counted the connection just closed, the index was refused and Media3 went back to the video data, which asked for the index again without end. mpv closes the previous file first and does not ask again.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Connections.kt#Connections` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Connections.kt#StopWhenRefused` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#connections`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/ConnectionsTest.kt` covers the wait. It also checks when a refusal deserves a retry, but not the retry itself.

**Evidence** The viewer's TV log shows three plays refused with 403, about 3.4 seconds each, over an hour after launch. On an emulator, Media3 1.5.1 played a 20-minute MKV from a local server that refused any connection within a second of the last one closing: 17 requests in 10 seconds without starting, against 5 requests and playback with this rule. Changing video went from two open connections to one. This ran in a small test app with the same player settings, not in Nightglass or on the viewer's account.

**Revisit** If a provider takes longer than 2 seconds to free a connection.
