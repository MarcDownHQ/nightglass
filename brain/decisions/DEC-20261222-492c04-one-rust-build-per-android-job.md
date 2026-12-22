# DEC-20261222-492c04 One rust build per android job

**Kind** Rule

**Status** active

**Who** The maintainer asked for faster pull request checks without weaker guarantees. The agent chose the design.

**When** 2026-12-22

**What** CI builds the regular and migration APKs of an ABI with `android.sh apks`, which compiles the app once and packages it twice. The app's Gradle file dates the files written by the wry, tauri and app build scripts (Kotlin sources, Gradle settings and the CDM helper in src-tauri/binaries) back to 2001 before Gradle asks Tauri for the library.

**Why** Tauri compiles the app before it starts Gradle, whose Rust task compiles it again. Cargo saw generated files newer than the build script run that wrote them and rebuilt tauri, wry and the app. The migration build then rewrote the web bundle, which compiled the app a third time.

**Where** `windows/scripts/android.sh#sign_apk` `windows/src-tauri/gen/android/app/build.gradle.kts` `.github/workflows/android.yml`

**Tests** The migration step in `.github/workflows/android.yml` reads both manifests. No check counts compilations: the build log should show the app compiling once.

**Evidence** Cargo's fingerprint log named the generated files. A local aarch64 build from a clean checkout on 2026-12-23 produced the same entries, with the same checksums, as two separate builds for both APKs. The Build step took 439 seconds in [run 50644641419](https://github.com/MarcDownHQ/nightglass/actions/runs/50644641419).

**Revisit** When Tauri stops compiling before Gradle, or a migration build needs different Rust code.
