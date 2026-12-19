# DEC-20261219-f1c1e2 Docs CI checks local links and brain sources on every PR

**Kind** Rule

**Status** active

**Who** The maintainer, on the repo-setup branch.

**When** 2026-12-14

**What** `scripts/check-docs.py` fails when a Markdown file in the tree links to a missing local file, or when a brain article other than BRAIN.md, an index or a decision record does not end with a Sources section linking to the implementation. Fenced blocks and inline code are skipped. The Docs workflow runs it on every PR and push to master, without a path filter.

**Why** Code-only moves can break the source links of brain articles, so the check cannot be limited to Markdown changes (testing guide).

**Where** `scripts/check-docs.py#prose_lines` `.github/workflows/docs.yml`

**Tests** No test of the script itself. `.github/workflows/docs.yml` runs it on every PR.

**Evidence** 22c7679 (2026-12-14) "check Markdown links and brain sources on every PR". 9498754 (2026-12-14) "ignore fenced examples and inline code in Markdown checks".

**Revisit** If heading fragments need checking too, or the brain changes how it cites sources.
