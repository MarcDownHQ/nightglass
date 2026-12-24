# DEC-20261219-e597b7 Shared repository checks from the new-repo template

**Kind** ADR

**Status** active

**Who** The maintainer asked for the configuration of their other repositories, including the decision backfill, to be adopted here. The checks and their pinned tools come from the shared template.

**When** 2026-12-19

**What** The managed files of the new-repo template check the baseline hashes, the decision register, the brain and new security findings, through the `check`, `gate`, `audit`, `decision` and `why` tasks and the Repository checks and PR evidence workflows. Decision records use dated random IDs, and every tracked file outside narrative Markdown is cited by an active record.

**Why** The same rules were otherwise kept by hand in each repository and drifted apart. Dated random IDs let parallel branches add records without a shared counter. Full coverage makes the reason for any file findable offline with `mise run why`.

**Where** `.repo/baseline.json` `.repo/stack.py` `.repo/decisions.py` `.repo/brain.py` `.repo/evidence.py` `.repo/scan` `.repo/security.py` `.repo/semgrep.yml` `mise-tasks/check` `mise-tasks/gate` `mise-tasks/audit` `mise-tasks/decision` `mise-tasks/why` `.github/workflows/baseline.yml` `.github/workflows/evidence.yml`

**Tests** `mise-tasks/check` and `mise-tasks/gate` run locally, `.github/workflows/baseline.yml` on each PR and weekly. The template's own tests live in the skills repository.

**Evidence** Template commits bcc5af7 (dated decision IDs), 5ecda2a (complete decision coverage) and a23e377 (2026-12-18) in the public skills repository github.com/Arzaroth/skills. Sibling repositories such as TokenGauge and TailGauge adopted it on 2026-12-18.

**Revisit** When the project needs a permanent exception or the managed files move into a versioned package.

**Alternatives** Keeping project-local scripts, which had already produced different validators, or loading the latest remote checks on every run, which would change checks without local review.

**Consequences** Managed files change only through the template and a resync. Every new file needs a record, and every changed file needs a decision or a `Decision-unchanged` line in its commit.
