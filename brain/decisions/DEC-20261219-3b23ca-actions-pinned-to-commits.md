# DEC-20261219-3b23ca Workflow actions are pinned to commits and updated monthly

**Kind** Rule

**Status** active

**Who** The maintainer, on the release-dry-run branch.

**When** 2026-12-08

**What** Every action a workflow uses is referenced by a full commit SHA with its release in a trailing comment. Dependabot proposes one grouped update for all of them each month.

**Why** unknown: the commit states the rule without a reason. The code shows that the pinned actions run in jobs that receive the release signing secrets.

**Where** `.github/dependabot.yml` `.github/workflows/*.yml`

**Tests** No automated check. Dependabot's monthly pull request, configured in `.github/dependabot.yml`, keeps the pins current.

**Evidence** ca36efd (2026-12-08) "actions are pinned to a commit, Dependabot proposes their updates once a month".

**Revisit** If GitHub lets a workflow require immutable action releases.
