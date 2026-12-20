# Nightglass

Start with [brain/BRAIN.md](brain/BRAIN.md) and its question index. All platforms share the
Tauri 2, Rust and Svelte 5 app in `windows/`. The [provider contract](contract/README.md)
and [Astro site](site/README.md) build separately. Read [DESIGN.md](DESIGN.md) for UI changes.

Use `mise run why -- <path-or-symbol>` before changing a rule. Record who decided what, when,
where and why in the [register](brain/decisions/README.md). Distinguish agent defaults from user
requirements. Use an ADR for architecture or costly reversals. Follow the
[brain skill](.claude/skills/brain/SKILL.md) and use `mise run decision new <slug>` for a rule or
append `--adr` for an ADR. Keep existing IDs. List records with `mise run decision index`.

## Working here

- Use a dedicated Worktrunk worktree for each change. From the main checkout, fetch `origin/master`,
  then `wt switch --create <branch> --base origin/master --no-cd`. Use `wt list` to locate it.
  The main checkout may contain unrelated work. If already in the right worktree, stay there.
- Prefix commit subjects with `[<branch>]`. Keep mechanical changes, behaviour and docs in
  reviewable layers. Keep each branch to at most 149 changed files.
- Keep the brain accurate in the same branch. The code settles disagreements.
  [ROADMAP.md](ROADMAP.md) covers planned work and [TODO.md](TODO.md) smaller items.
  Write code, comments and documentation in English. Record viewer-facing changes under `[Unreleased]`
  in [CHANGELOG.md](CHANGELOG.md). That section becomes the release notes.

## Boundaries to preserve

- Shell selection is independent of native playback. Test the affected desktop, phone and TV paths.
  Keep TV controls reachable by remote and Back. Pair English `t` keys with entries in `fr.ts`.
- Keep provider behaviour behind `Provider`. Match Tauri commands, events and serialized Rust models
  to their TypeScript consumers. Keep source credentials and signed URLs out of logs, fixtures and
  WebView preferences. Preserve encryption of sources and cached catalogues.
- Extend WIT through optional interfaces. Keep the compatibility world and previous binary fixtures
  working. The contract has its own tags and does not follow the app version.
- Never put protected or provider-vetoed media in a shared pool. Preserve the difference between
  following a guest's own stream, repairing missing segments and opt-in restreaming.

## Checks

Never use the desktop keyring for tests or start a keyring daemon in the host session. Linux
unit tests use an in-memory key. Run Secret Service tests only through
`bash scripts/test-keyring.sh` from `windows/`. Keep native Linux UI smoke tests inside
a disposable container with private home, XDG directories, display, D-Bus and keyring sockets
before starting any daemon. Stop if isolation is unavailable. Neither `dbus-run-session`
alone nor `NG_KEYCHAIN_ACCOUNT` isolates credentials.

Run `mise run check` while editing and `BASE_REF=origin/master mise run gate` on committed work.
`.repo/lint` and `.repo/test` hold the project checks; the [testing guide](brain/architecture/testing.md)
lists their prerequisites, the platform checks left to CI and the 98% coverage target.
Use `mise run audit` for full history, dependency and documentation checks.
Run `npm ci` in `windows/` and `site/` on first use.

## Completion

- Correct affected brain pages in the same branch. Cite implementation and tests.
  Maintain [contract paths](brain/impact.json). For an unchanged mapped page,
  explain why in a commit body with `Brain-unchanged: path.md | reason`.
- Use the shared `babysit-pr` skill. Open a topic branch PR on
  `MarcDownHQ/nightglass` and make it ready. Never push directly to master.
  Use local OCR for the initial review and at most one delta. This project
  has no hosted OCR enrollment.
- The two-attempt limit covers OCR across the PR, including failures.
  A corrective push can cause an automatic CodeRabbit reaction. Respect
  its shared slot and push without asking again when delivery is authorized.
  Keep fixing verified defects after the last delta, especially High and
  Critical findings from any reviewer. Coordinate one batch per head,
  add regression evidence, run the gate and push the branch without asking
  for another review. Recheck earlier findings and the full corrective diff
  from the last reviewed SHA. Never waive required checks or approvals.
  Weigh these questions:
  - **Correctness and lifetime.** Can a slow refresh, prompt or retry win after removal, a second
    tune or a tile swap? Do stop and disconnect release native players, relay state and tasks?
  - **Provider and data boundaries.** Old Wasm fixtures and absent optional exports, limits on
    untrusted input, Rust and TypeScript shapes, credentials in URLs and encrypted cache recovery.
  - **Playback and sync.** libmpv and Media3, view identity versus grid order, units on each clock,
    user gestures versus recovery. Protected and vetoed streams must not reach peers through
    repair or restreaming.
  - **Interaction.** Remote focus, Back and held OK, touch and keyboard equivalents, the video
    surface after scrolling or resizing, and English and French labels.
  - **Reuse and tests.** Duplicated rules across shells or providers, failure paths, stale responses
    and compatibility alongside success.
- App and contract changes run under the Release workflow; check the jobs the changed paths start
  and name any platform left untested. Merge the reviewed head with a merge commit to keep the
  layers, verify it on `origin/master`, then remove the worktree with `wt remove`.
- Keep changes in Unreleased until an app release is requested, then use the
  [release](.claude/skills/release/SKILL.md) skill. Project skills live in `.claude/skills/`
  and are also available through `.agents/skills/`.
