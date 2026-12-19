# DEC-20261219-6ab9ee The CDM helper is built by the app's build script as a sidecar

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-26

**What** build.rs builds nightglass-cdm in its own target directory, copies it to `binaries/nightglass-widevine-<triple>` for `bundle.externalBin`, and joins both macOS architectures with lipo. The copies, Cargo's target and Tauri's generated schemas stay untracked.

**Why** d38213f: Cargo cannot make one crate's binary a build input of another. A separate target directory avoids waiting on the build that runs the script, and a distinct name keeps tauri-build's copy apart from Cargo's.

**Where** `windows/src-tauri/build.rs#build_helper` `windows/src-tauri/tauri.conf.json#externalBin` `windows/src-tauri/.gitignore`

**Tests** No unit test. Every platform workflow, such as `.github/workflows/linux.yml`, builds a bundle with the helper.

**Evidence** d38213f (2026-11-26) "Paquets : nightglass-cdm construit avec l'app et livré à côté d'elle" (built with the app and shipped beside it). d8b948b (2026-11-06) created the ignore file for target and the schemas.

**Revisit** If Cargo artifact dependencies become stable.
