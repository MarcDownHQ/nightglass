# DEC-20261219-a51042 The generated Android project is tracked, its build outputs are not

**Kind** Rule

**Status** active

**Who** mirecalu committed the project. The maintainer has maintained it since.

**When** 2026-11-14

**What** The project that `tauri android init` generates under gen/android is committed. The Gradle wrapper, buildSrc Rust plugin, settings, properties, root build file, editor config, theme and colour values and the unused template layout stay as generated. The manifest, app build file, MainActivity, ProGuard rules, Kotlin plugins and their test, launcher drawables and backup rules are hand-maintained. Files Tauri rewrites on each build, jniLibs, local and signing properties are ignored.

**Why** unknown: 92cb48c gives no reason. The tree holds hand-written Kotlin and manifest entries that `tauri android init` would not recreate, and CI builds and tests from it without running init.

**Where** `windows/src-tauri/gen/android/.gitignore` `windows/src-tauri/gen/android/app/.gitignore` `windows/src-tauri/gen/android/.editorconfig` `windows/src-tauri/gen/android/build.gradle.kts` `windows/src-tauri/gen/android/settings.gradle` `windows/src-tauri/gen/android/gradle.properties` `windows/src-tauri/gen/android/gradlew` `windows/src-tauri/gen/android/gradlew.bat` `windows/src-tauri/gen/android/gradle/wrapper/*` `windows/src-tauri/gen/android/buildSrc/**` `windows/src-tauri/gen/android/app/src/main/res/values/*` `windows/src-tauri/gen/android/app/src/main/res/values-night/themes.xml` `windows/src-tauri/gen/android/app/src/main/res/layout/activity_main.xml`

**Tests** `.github/workflows/android.yml` builds the APKs and runs the JVM tests from this directory.

**Evidence** 92cb48c (2026-11-14) committed the project. 6bd4749 (2026-12-13) extended the ignore list. 7c91850 (2026-12-15) moved the Kotlin sources to the dev/marcdown package layout. gradle.properties carries a Tauri template workaround marked for removal in Tauri v3.

**Revisit** On a Tauri major upgrade that regenerates the Android template.
