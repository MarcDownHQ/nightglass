---
name: feature-treatment
description: Review and land a finished Nightglass branch. Use for feature treatment, treating a named worktree, or a request to review, fix and merge a feature. Covers the branch review, brain update, checks, PR and merge.
---

# Feature treatment

Work in the requested branch's worktree (`wt list`). Respect a narrower request such as review only
or stop at the PR. Keep the user's main checkout and unrelated changes intact.

## Prepare

Fetch `origin` and confirm the base, normally `origin/master`. Rebase private, unreviewed work on
the base. Preserve published review history by merging the base into a reviewed branch when needed.
Resolve conflicts against both sides' intent and rerun affected checks. After updating, count files
with `git diff --name-only origin/master..HEAD | wc -l`. Above 149 split at a reviewable boundary
before landing. Use the actual base for stacked work.

## Review and fix

Review `git diff origin/master...HEAD` and each commit. Run independent read-only reviews in parallel
when available, grouping the relevant questions below. Ask for a file, line, failure scenario and
evidence for each finding.

- **Correctness and lifetime.** Can a slow refresh, prompt or retry win after removal, a second tune
  or a tile swap? Do stop and disconnect release native players, relay state and tasks?
- **Provider and data boundaries.** Check old Wasm fixtures and absent optional exports, limits on
  untrusted input, Rust/TypeScript shapes, credentials in URLs and encrypted cache recovery.
- **Playback and sync.** Check libmpv and Media3, view identity versus grid order, units on each
  clock and user gestures versus recovery. Verify protected and vetoed streams cannot reach peers
  through either repair or restreaming.
- **Interaction.** Check remote focus, Back and held OK, touch and keyboard equivalents, the video
  surface after scrolling or resizing, and English and French labels.
- **Reuse and tests.** Look for duplicated rules across shells or providers. Prefer a shared pure
  rule with a regression test. Check failure paths, stale responses and compatibility alongside success.

Reproduce or verify each finding against the source. Fix confirmed issues in focused commits on top
of reviewed work. Record concrete deferred work in `TODO.md`. Apply the [brain checklist](../brain/SKILL.md)
and verify the changelog before landing.

## Gate and land

Run `python3 scripts/check-docs.py` and the affected [testing guide](../../../brain/architecture/testing.md)
checks. For app changes run the UI and Rust suites including the Wasm example. For contract changes
also run the feature matrix and host compatibility tests. Build the site when it changed. Exercise
affected native paths where available and name any untested platforms. Check each layer independently.
The coverage target is 98% of lines. Report any available measurement and enforce the floor when
measurement is in place. Passing tests alone give no coverage figure.

For a landing request, push the branch to `origin` (GitHub, `MarcDownHQ/nightglass`), open or
update its PR, and check the jobs triggered by the actual paths. App and contract changes run under
Release. Packaging changes also exercise release assembly when signing keys are available.
Resolve blocking review findings and failures before merging the reviewed head.
Preserve commit layers with a merge commit. Verify the merge on `origin/master` before removing
the finished branch's clean worktree with `wt remove`. Leave unrelated worktrees alone.

Report the PR, fixes, checks and anything still open. Keep changes in Unreleased until an app release
is requested, then use [release](../release/SKILL.md).
