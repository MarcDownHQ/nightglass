# DEC-20261219-5da151 Android HTTPS uses the platform trust store and ring

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-install branch.

**When** 2026-12-13

**What** MainActivity loads the Rust library and calls `initTls` before Tauri starts. It installs ring as the rustls crypto provider and initialises rustls-platform-verifier with the Android context. Gradle reads the verifier's version from Cargo.lock to fetch its AAR, and ProGuard keeps the classes called through JNI.

**Why** android.rs: every HTTPS client can then use the Android trust store. On older TV kernels without getrandom(), AWS-LC can wait indefinitely for entropy, so ring's random source is used, as for source storage.

**Where** `windows/src-tauri/src/android.rs#init_tls` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MainActivity.kt#initTls` `windows/src-tauri/gen/android/app/proguard-rules.pro` `windows/src-tauri/gen/android/app/build.gradle.kts#verifierVersion`

**Tests** `.github/workflows/android.yml` builds minified release APKs. No runtime test.

**Evidence** 67ec370 (2026-12-13) added the verifier, the ring provider, the ProGuard rule and the AAR version lookup. 6bd4749 (2026-12-13) also made MainActivity keep light system bar icons over the dark page.

**Revisit** If rustls-platform-verifier ships through Maven Central or AWS-LC works on those kernels.
