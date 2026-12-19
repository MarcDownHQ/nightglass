# DEC-20261219-8d1b3b Packaging PRs run the whole release except publication

**Kind** Rule

**Status** active

**Who** The maintainer, on the release-dry-run and repo-setup branches.

**When** 2026-12-08

**What** A PR that changes a platform or release workflow, a packaging script, a Tauri config, the app manifests, the release script or the release key runs the same signed assembly as a tag and uploads the result as an artifact instead of drafting a release. Its notes come from Unreleased. New commits cancel superseded PR runs, and runs for one tag are serialized.

**Why** unknown: the commits state the behaviour without a reason. The code shows the preview assembles the same packages that passed the install checks, so a packaging change is exercised before a tag depends on it.

**Where** `.github/workflows/release.yml`

**Tests** No separate check. The scope step of the frontend job in `.github/workflows/release.yml` decides when a PR gets a preview.

**Evidence** e73f8f8 (2026-12-08) "a PR that touches packaging runs the whole release except publication, and keeps its result". ffa9739 (2026-12-08) took preview notes from Unreleased. fce987e and 3a648c4 (2026-12-14) shared the platform builds and scoped previews to packaging inputs. bebd0bf (2026-12-14) serialized manual and automatic builds of one tag.

**Revisit** If packaging inputs move outside the paths the scope step lists.
