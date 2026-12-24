# DEC-20261219-4b3b52 One release and update manifest for every platform

**Kind** Rule

**Status** active

**Who** Guillaume Marchand set up the shared Windows and macOS release. Later platforms joined it.

**When** 2026-11-09

**What** One tag builds every platform, and a final job waits for all of them before assembling one draft release and one `latest.json`.

**Why** Installed apps look up a single latest release. Separate platform releases could leave an updater reading another platform's release, without its own files.

**Where** `.github/workflows/release.yml`

**Tests** `.github/workflows/release.yml` runs a packaging dry run on pull requests. No test reads latest.json back.

**Evidence** b91bc03 (2026-11-09) "Release commune Windows + macOS sur un tag v*". Moved from the former brain/decisions.md entry "Publish the desktop updates together".

**Revisit** If a platform needs its own release cadence or update channel.
