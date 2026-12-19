# DEC-20261219-6ba2f8 macOS builds sign ad hoc unless Apple credentials are present

**Kind** Rule

**Status** active

**Who** Guillaume Marchand chose ad hoc signing. The maintainer added Developer ID signing.

**When** 2026-11-09

**What** The macOS bundle is signed ad hoc without the hardened runtime by default. With the Apple secrets, CI merges tauri.macos-signed.conf.json to sign with a Developer ID under the hardened runtime, notarize and staple. Entitlements.plist then disables library validation.

**Why** 517b0a0: the hardened runtime refuses the ad hoc signed libmpv. The entitlement lets the CDM helper load Google's Widevine library, which another team signs.

**Where** `windows/src-tauri/tauri.macos.conf.json#hardenedRuntime` `windows/src-tauri/tauri.macos-signed.conf.json` `windows/src-tauri/Entitlements.plist` `.github/workflows/macos.yml` `.github/workflows/release.yml`

**Tests** `.github/workflows/macos.yml` merges the signed config when the Apple secrets are set. No test checks the entitlement. The install job in `.github/workflows/macos.yml` runs codesign, and once notarized spctl and stapler validate, on the .dmg app and the update archive.

**Evidence** 517b0a0 (2026-11-09) "macOS : libmpv LGPL embarqué" (embedded LGPL libmpv), signed ad hoc. 28dfc65 (2026-12-08) signs with a Developer ID under the hardened runtime, notarizes and staples the disk image. 28dfc65 (2026-12-08) "with the Apple secrets, the app is signed Developer ID under the hardened runtime, notarized, and the .dmg stapled".

**Revisit** If Widevine no longer needs a library signed by another team, or Apple changes library validation.
