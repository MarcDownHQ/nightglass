# DEC-20261220-511bc0 Review and delivery

**Kind** Rule

**Status** active

**Who** The maintainer requested PR delivery and autonomous fixes even when automated review has finished.

**When** 2026-12-20

**What** Require a ready PR on GitHub and retain local OCR with at most one delta. Preserve merge commits and the platform checks. Count OCR attempts, including failures, separately from fixes and incidental third-party bot reactions. Continue fixing verified defects, especially High and Critical findings. Verify corrections against the last reviewed commit and retain required checks and approvals.

**Why** Direct delivery can bypass the reviewer. Limiting repairs can leave a confirmed blocker in the final change. Checking corrective commits directly avoids another model pass.

**Where** `AGENTS.md`

**Tests** `mise-tasks/gate` checks the committed change against its base. The delivery agent must separately verify review history, the corrective diff and required checks.

**Evidence** On 2026-12-20 the maintainer reported direct pushes and agents stopping after a second review. The shared babysit-pr skill coordinates fixes per head.

**Revisit** When the review provider, branch policy or required checks change.
