# DEC-20261219-3005bf New worktrees copy npm dependencies from the main checkout

**Kind** Rule

**Status** active

**Who** The maintainer, on the repo-setup branch.

**When** 2026-12-14

**What** The Worktrunk post-start hook runs wt step copy-ignored with --require-include, which copies only the ignored paths listed in `.worktreeinclude`: the app's and the site's node_modules.

**Why** AGENTS.md asks for a dedicated worktree per change, and each would otherwise need its own npm ci (testing guide). The allowlist keeps other ignored files out of the copy.

**Where** `.config/wt.toml` `.worktreeinclude`

**Tests** No automated check. `.config/wt.toml` runs only when Worktrunk creates a worktree.

**Evidence** 95cec1a (2026-12-14) "expose the app icon and reuse npm dependencies in new worktrees".

**Revisit** If npm dependencies move to a shared store.
