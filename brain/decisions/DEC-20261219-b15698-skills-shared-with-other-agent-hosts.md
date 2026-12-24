# DEC-20261219-b15698 Project skills are shared with other agent hosts

**Kind** Rule

**Status** active

**Who** The maintainer, on the repo-setup branch. The shared template later required the same layout, and retiring feature-treatment in favour of the shared babysit-pr skill follows it.

**When** 2026-12-14

**What** The brain and release skills live once under `.claude/skills/` and are exposed under `.agents/skills/` as relative symlinks. Branch delivery uses the shared babysit-pr skill, with the project's review questions kept in AGENTS.md.

**Why** Claude Code and Codex both work in this repository, and one copy of each skill keeps them in agreement. A project copy of branch delivery had duplicated the shared skill and drifted from it.

**Where** `.agents/skills/*`

**Tests** No check requires the links. `.repo/brain.py` treats a symlinked skill directory as an alias when it validates links.

**Evidence** 2ae7edc (2026-12-14) "share Nightglass instructions and project skills across Claude and Codex". The new-repo template asks to link brain and release into `.agents/skills/` and to retire feature-treatment on migration.

**Revisit** If an agent host forbids symlinks; short Markdown entry points then replace them.
