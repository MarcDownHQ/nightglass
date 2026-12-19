# DEC-20261219-da8d3d The interface is a Svelte and TypeScript page built by Vite for the Tauri WebView

**Kind** Rule

**Status** active

**Who** Guillaume Marchand, in the Windows port co-authored with Claude.

**When** 2026-11-06

**What** The WebView loads `index.html`, which starts `src/main.ts`. Vite compiles the Svelte components and strict TypeScript, serving on port 5173 with a strict port for development and building to `dist` with a Chrome 120 target. The dev watcher ignores `target`, `src-tauri` and `core`. svelte-check type-checks every `.ts` and `.svelte` file under `src`.

**Why** The Tauri config points its dev URL at localhost:5173 and its frontend at `../dist`, so a different or shifting port would leave the window blank. Cargo locks its build output while compiling and the Rust side has its own watcher, so Vite must not watch it. The Chrome 120 target follows WebView2 being an evergreen Chromium, as the config comment says.

**Where** `windows/vite.config.ts` `windows/svelte.config.js` `windows/tsconfig.json` `windows/index.html`

**Tests** `windows/package.json` defines npm run check (svelte-check) and npm test (Vitest), which the platform workflows such as `.github/workflows/linux.yml` run on every build.

**Evidence** d8b948b (2026-11-06) "Portage Windows : app Tauri + libmpv et NightglassCore en Rust" (Windows port with a Svelte interface) created all four files, unchanged since. windows/src-tauri/tauri.conf.json sets devUrl to http://localhost:5173 and frontendDist to ../dist.

**Revisit** When the build target no longer suits WebKit on macOS and Linux, or Tauri's dev URL changes.
