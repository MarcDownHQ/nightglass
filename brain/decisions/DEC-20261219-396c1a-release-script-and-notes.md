# DEC-20261219-396c1a Releases are cut by scripts/release.sh from the changelog

**Kind** Rule

**Status** active

**Who** The maintainer, on the changelog branch.

**When** 2026-12-08

**What** `scripts/release.sh bump` dates the Unreleased section and sets the Tauri, Cargo and npm versions on a release branch. `tag` tags only a clean master level with origin/master whose manifests agree and whose changelog has the version's section. The Release workflow takes the notes from that section and fails a tag without it.

**Why** The Unreleased section becomes the release notes (AGENTS.md), so a tag without a dated section would publish a release without notes. The checks keep the tag, the manifests and the notes on one version.

**Where** `scripts/release.sh#notes` `.github/workflows/release.yml`

**Tests** No test of the script. `.github/workflows/release.yml` calls its notes command in every preview and tag build.

**Evidence** b9ac897 (2026-12-08) "scripts/release.sh: bump the version and date the changelog, push the tag, extract the notes". ac5c4ba (2026-12-08) "the notes come from the changelog section, the release fails without it".

**Revisit** If releases move to a tool that maintains the changelog itself.
