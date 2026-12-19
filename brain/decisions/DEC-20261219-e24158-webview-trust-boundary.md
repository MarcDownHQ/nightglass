# DEC-20261219-e24158 Webview trust boundary

**Kind** ADR

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Only bundled scripts may run. Allow remote artwork over HTTP and HTTPS, local fonts, inline styles for component layout and the native IPC endpoints. Reserve Vite's public environment for NIGHTGLASS_PUBLIC_ variables and enter credentials at runtime.

**Why** Provider artwork has arbitrary origins. It does not need permission to load scripts. A synthetic Xtream password appeared in a production build before this change.

**Where** `windows/vite.config.ts` `windows/src-tauri/tauri.conf.json` `windows/src/lib/AddSource.svelte`

**Tests** `.github/workflows/release.yml` builds with a synthetic preset and checks for its absence. `.repo/scenario.py` loads all three shells under the configured policy with synthetic artwork.

**Evidence** The maintainer approved WebView hardening and removing build-time Xtream credentials on 2026-12-19.

**Revisit** When adding another WebView resource type or IPC endpoint.

**Alternatives** Keeping VITE_ variables available and guarding a single form still exposes them to other consumers.

**Consequences** Local builds must enter credentials through the source form. Native playback fetches media outside the WebView.
