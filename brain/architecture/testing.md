# Testing

## Repository checks

From the root, `mise run check` verifies the shared baseline files, the decision register and the
brain, then runs [`.repo/lint`](../../.repo/lint): the docs check, Svelte checks and every Clippy pass
below. On committed work, `BASE_REF=origin/master mise run gate` also requires a decision or a
`Decision-unchanged` line for each changed file, runs [`.repo/test`](../../.repo/test) (Vitest, the Rust
workspace tests and the site build), checks mapped brain pages and scans the branch for new security
findings. `mise run audit` scans the whole history and every tracked file. The
[Repository checks workflow](../../.github/workflows/baseline.yml) runs the same checks on PRs and the
audit weekly. The keyring sandbox, Android, packaging and install checks stay in the platform workflows.

## Pull request comparisons

The [workload](../../.repo/scenario.py) builds both versions of the app from Git archives. A headless
Chromium session loads each build with a synthetic catalogue and intercepted requests. It captures
the desktop, TV and phone Live screens at a fixed time. Separately, Node groups 20,000 feeds using
the app's lineup code. The timings include starting Node. Each side gets a warm-up and eleven samples.
Treat the median, p95, peak memory and pixel differences as review evidence. Unrelated paths skip it.

The driver compares the unique merge base with the PR head. The artifact keeps
the original base and head IDs and records the merge base as `measured_base`.
Each timed sample has 60 seconds before the driver stops its process group.
CI selects Node 24.22.2 from the project tool configuration.

For a local comparison use Linux with GNU time at /usr/bin/time and a Python environment containing
Pillow 12.2.0 and Playwright 1.66.1 with Chromium headless shell. Set BASE and HEAD to commit IDs,
then run `python3 -B .repo/evidence.py compare`. The output is comparison.json.

## Documentation

Run `python3 scripts/check-docs.py` from the repository root for documentation and skills.
Docs CI runs on every PR, including code-only moves that could break source links.
It checks file destinations of local Markdown links and the final Sources section of each brain
article. Verify heading fragments and claims against the implementation during review.

## App

Use `mise install` for the pinned Node 24, Rust, Wasm, Clippy and coverage tools. See the [app guide](../../windows/README.md) for native
prerequisites. On Linux, check WebKitGTK 4.1, libmpv, CMake and libclang.
Use rustup's Cargo and Rust compiler together. The plugin-host tests invoke Cargo again to compile
the example for Wasm, so a distribution Cargo earlier on PATH can break an otherwise native test run.

From `windows/`, run the checks for the area being changed. Start with `npm ci` in a clean checkout
or after a lockfile change. With Worktrunk, the [post-start hook](../../.config/wt.toml) can reuse
the main checkout's [npm directories](../../.worktreeinclude) once that checkout has the allowlist.

```sh
npm run check
npm test
rustup target add wasm32-wasip2
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --manifest-path plugin-example/Cargo.toml --target wasm32-wasip2 -- -D warnings
cargo clippy --locked --manifest-path plugin-example/Cargo.toml --target wasm32-wasip2 --no-default-features -- -D warnings
cargo test --locked --workspace
```

For a faster loop use `npm test -- src/tv/focus.test.ts`, `cargo test -p nightglass-core` or
`cargo test -p nightglass-sync`. The interface's unit tests compile Svelte as the app does, without a DOM
([DEC-20261226-72b78e](../decisions/DEC-20261226-72b78e-tests-compile-svelte-for-client.md)). Linux unit tests encrypt with a random process-local key.
After the workspace build, run [`bash scripts/test-keyring.sh`](../../windows/scripts/test-keyring.sh)
to exercise Secret Service. It requires Bubblewrap, GNOME Keyring, D-Bus, gdbus and Python 3.
On Ubuntu 24.04 the Linux job loads a temporary AppArmor profile for a job-specific copy of
Bubblewrap so it can configure its own network namespace. The job unloads the profile when the test exits.
The harness runs the encryption test first with no bus, then starts a private bus without service activation
and a keyring inside a fresh memory-backed filesystem. The sandbox has no host home, runtime
sockets, display or network access. If the sandbox fails, stop. Never start a test keyring
in the desktop session. On Android,
`sh scripts/android.sh check` checks prerequisites. CI builds regular and migration APKs for both ARM variants and checks their package IDs.
After an Android build generates the Tauri project files, run
`./gradlew :app:testUniversalDebugUnitTest` from `windows/src-tauri/gen/android` for transfer tests.

Use synthetic data for routine tests. The [integration test](../../windows/core/tests/integration.rs)
takes optional provider settings from the environment. The [mock Xtream service](../../windows/scripts/mock-xtream.py)
covers movies and episodes. For a debug smoke test, use a separate `NG_KEYCHAIN_ACCOUNT` for the source file
and the [automation hooks](../../windows/src/lib/automation.ts) to seed and tune a channel.
This selects only the source filename. The encryption key, WebView, plugins and caches remain shared.
Use a disposable container for Linux UI smoke tests, with a private home, XDG directories, display,
D-Bus and keyring sockets set up before starting any daemon. The
[package smoke test](../../windows/scripts/linux-smoke.sh) uses private, disconnected bus addresses.
A separate session bus alone still leaves the desktop keyring files and control socket exposed.

## Contract and site

From `contract/`, check the feature sets used by Contract CI. CI also builds the WIT package with `wkg`.

```sh
for features in "" filter license sharing progressive filter,license,sharing,progressive; do
  cargo clippy --target wasm32-wasip2 --features "$features" -- -D warnings || exit 1
done
```

From `site/`, run `npm ci`, then `node --test worker/license.test.mjs admin/admin.test.mjs` and `npm run build`. The tests use in-memory SQLite, test keys and simulated orders. The gate and Site workflow run both suites. Astro checks the types and builds both languages.

## CI builds and caches

[Release](../../.github/workflows/release.yml) is the entry point for app and contract changes,
including PRs and pushes to `master`. Markdown-only edits skip native builds. The frontend job
runs Svelte checks and Vitest once on Node 24. The four reusable platform workflows build in
parallel, including both Android ABIs. A standalone platform dispatch also runs its own UI checks.
Each desktop workflow runs Clippy and the tests in one job and packages the app in another at the
same time. The install checks wait for the packages, and a pull request needs every job.
The Android job compiles the app once per ABI and packages it as the regular and migration APKs.

On a PR, the frontend job compares the merge commit with its first parent to decide whether
the packaging inputs changed. A release preview uses the same packages that passed installation.
New commits cancel superseded PR runs. Tags build fresh packages and wait for every platform
and the frontend before publication can start.

Only pushes to `master` save Rust caches. PRs, tags and manual builds can restore those dependencies.
Android uses separate keys per ABI and shares one cache of Gradle's downloads. To reproduce the smaller CI builds locally, set
`CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0` for the Cargo commands above.
This removes debug symbols from development builds in CI and leaves local defaults alone.

## Coverage

Run `mise run coverage` from the root after `mise install` and `npm ci` in windows/.
The [coverage workflow](../../.github/workflows/coverage.yml) runs the same task on Ubuntu.
The two line floors are independent. Raise each as the tests improve toward the 98% project target.

| Suite | Initial floor | Scope |
| --- | --- | --- |
| `npm run coverage` in windows/ | 23% | Istanbul instruments TypeScript and Svelte in src, including components that no test imports. Test files are excluded. |
| cargo-llvm-cov | 77.5% | Linux Rust workspace with the test support modules excluded. The report uses the instrumented build, including inline unit tests. |

These reports do not measure other native targets, the standalone Wasm projects or the Astro site.
The [remaining coverage work](../../TODO.md) includes those gaps. The normal branch gate keeps the
uninstrumented suites for fast feedback. The coverage job fails if either measured floor slips.

## Sources

- [Workflow](../../.github/workflows/evidence.yml), [paired measurements](../../.repo/evidence.py) and [workload](../../.repo/scenario.py)

- [Coverage task](../../mise-tasks/coverage), [coverage CI](../../.github/workflows/coverage.yml)

- [Lint](../../.repo/lint), [tests](../../.repo/test), [Repository checks](../../.github/workflows/baseline.yml)
- [Docs check](../../scripts/check-docs.py), [Docs CI](../../.github/workflows/docs.yml)
- [App scripts](../../windows/package.json), [plugin integration test](../../windows/plugin-host/tests/example.rs),
  [Android build](../../windows/scripts/android.sh)
- [Key storage](../../windows/src-tauri/src/sources.rs), [keyring test](../../windows/scripts/test-keyring.sh),
  [package smoke test](../../windows/scripts/linux-smoke.sh)
- [Linux](../../.github/workflows/linux.yml), [Android](../../.github/workflows/android.yml),
  [Contract](../../.github/workflows/contract.yml), [Site](../../.github/workflows/site.yml)
