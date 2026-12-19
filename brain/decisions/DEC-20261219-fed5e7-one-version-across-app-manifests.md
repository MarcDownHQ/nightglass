# DEC-20261219-fed5e7 One app version across the manifests

**Kind** Rule

**Status** active

**Who** The maintainer, on the changelog branch, wrote the bump script. The version fields themselves date from Guillaume Marchand's Windows port.

**When** 2026-12-08

**What** The app version is set only by `scripts/release.sh bump`, which writes the same X.Y.Z to the Tauri config, the app crate, the npm manifest and both lockfiles. `scripts/release.sh tag` refuses to tag when they disagree. A release commit cites this record with a `Decision:` line instead of one `Decision-unchanged` line per bumped file.

**Why** The updater compares the Tauri version, the store packages read the crate and npm versions, and a mismatch would ship a build that reports another version than its tag. One record keeps each version bump explained without hand-written reasons per file.

**Where** `scripts/release.sh` `windows/src-tauri/tauri.conf.json` `windows/src-tauri/Cargo.toml` `windows/package.json` `windows/package-lock.json` `windows/Cargo.lock`

**Tests** `scripts/release.sh` checks the manifests before tagging. No automated test runs it.

**Evidence** b9ac897 (2026-12-08) added the bump, tag and notes commands. d8b948b (2026-11-06) introduced the Tauri config and app crate versions.

**Revisit** When a new file carries the app version, add it to the bump and to this record.
