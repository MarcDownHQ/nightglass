# DEC-20261219-d320c3 Release checksums are signed with the release key kept in the repository

**Kind** Rule

**Status** active

**Who** The maintainer, on the release-checksums branch.

**When** 2026-12-08

**What** The release job lists every published file in SHA256SUMS and signs it with the release GPG key, whose fingerprint the workflow pins. Before anything is drafted it verifies the signatures with only the committed public key imported, and it attaches that key to the release.

**Why** Viewers check a download against the public key in the repository, as windows/README.md describes, rather than against a key served with the files. Verifying with the committed key catches a secret that no longer matches it.

**Where** `.github/workflows/release.yml#SIGNING_KEY` `nightglass-release-key.asc`

**Tests** `.github/workflows/release.yml` verifies SHA256SUMS.asc in a fresh keyring holding only `nightglass-release-key.asc`, in every preview and tag build.

**Evidence** da1d69c (2026-12-08) "SHA256SUMS of every file, signed by the release GPG key whose public key is in the repository".

**Revisit** If the release key is rotated or expires.
