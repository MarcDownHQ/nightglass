# Nightglass

Start with [brain/BRAIN.md](brain/BRAIN.md) and its question index. All platforms share the
Tauri 2, Rust and Svelte 5 app in `windows/`. The [provider contract](contract/README.md)
and [Astro site](site/README.md) build separately. Read [DESIGN.md](DESIGN.md) for UI changes.

## Working here

- Use a dedicated Worktrunk worktree for each change. From the main checkout, fetch `origin/master`,
  then `wt switch --create <branch> --base origin/master --no-cd`. Use `wt list` to locate it.
  The main checkout may contain unrelated work. If already in the right worktree, stay there.
- Prefix commit subjects with `[<branch>]`. Keep mechanical changes, behaviour and docs in
  reviewable layers. Keep each branch to at most 149 changed files.
- Keep the [brain](.claude/skills/brain/SKILL.md) accurate in the same branch. The code settles
  disagreements. [ROADMAP.md](ROADMAP.md) covers planned work and [TODO.md](TODO.md) smaller items.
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

## Checks and skills

Never use the desktop keyring for tests or start a keyring daemon in the host session. Linux
unit tests use an in-memory key. Run Secret Service tests only through
`bash scripts/test-keyring.sh` from `windows/`. Keep native Linux UI smoke tests inside
a disposable container with private home, XDG directories, display, D-Bus and keyring sockets
before starting any daemon. Stop if isolation is unavailable. Neither `dbus-run-session`
alone nor `NG_KEYCHAIN_ACCOUNT` isolates credentials.

Run `python3 scripts/check-docs.py` at the root. The [testing guide](brain/architecture/testing.md)
lists the full commands, including Wasm, native prerequisites and the 98% coverage target.
From `windows/` use `npm run check` and `npm test` for the UI, and
`cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo test --locked --workspace` for Rust.
From `site/` use `npm run build`. Run `npm ci` in each relevant npm project on first use.

Use [feature-treatment](.claude/skills/feature-treatment/SKILL.md) to review and land a finished
branch and [release](.claude/skills/release/SKILL.md) for an app release. Project skills live in
`.claude/skills/` and are also available through `.agents/skills/`.
