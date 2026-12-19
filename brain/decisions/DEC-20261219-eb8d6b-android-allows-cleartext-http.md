# DEC-20261219-eb8d6b Android release builds allow cleartext HTTP

**Kind** Rule

**Status** active

**Who** mirecalu enabled cleartext traffic. The maintainer removed the verifier's network configuration.

**When** 2026-11-14

**What** Debug and release builds allow cleartext traffic, and the manifest removes the network security configuration that the verifier AAR would merge in.

**Why** IPTV panels serve playlists and streams over plain HTTP, and the local playback relay is HTTP. The verifier's configuration would override that policy.

**Where** `windows/src-tauri/gen/android/app/build.gradle.kts#usesCleartextTraffic` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml#networkSecurityConfig`

**Tests** No automated check. Cited: `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml`.

**Evidence** 92cb48c (2026-11-14) set the cleartext placeholder. 67ec370 (2026-12-13) removed the network configuration the verifier AAR merges in.

**Revisit** If providers move to HTTPS and the relay can be scoped to loopback.
