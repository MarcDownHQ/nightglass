# DEC-20261219-47be76 Android APKs are signed with the pinned release key

**Kind** Rule

**Status** active

**Who** The maintainer, on the android-release-key branch.

**When** 2026-12-06

**What** CI signs every APK with the ANDROID_KEYSTORE secret and checks each signer's certificate against RELEASE_CERT. A tag without the secret fails. Local and fork builds fall back to a debug key.

**Why** The debug key was generated anew on each runner, so every version had its own key and Android refused the update (2e99da0). apksigner also lists a V3.0 signer, so every listed signer must match the pin.

**Where** `.github/workflows/android.yml` `windows/scripts/android.sh`

**Tests** The release key step in `.github/workflows/android.yml` runs apksigner verify on every APK.

**Evidence** 2e99da0 (2026-12-06) "APKs are signed with the release key, a version installs over the previous one". e48e5c5 (2026-12-06) required every signer to carry the pinned certificate.

**Revisit** If the app adopts store-managed signing or rotates the key with a signing lineage.
