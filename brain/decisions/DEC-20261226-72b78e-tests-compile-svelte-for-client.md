# DEC-20261226-72b78e Unit tests compile Svelte as the app does

**Kind** Rule

**Status** active

**Who** Agent choice during the screen pass the user asked for, after a second model found a defect the tests could not see. Not a user requirement.

**When** 2026-12-26

**What** Vitest runs in an environment of its own, `svelte-client`, so that Svelte compiles `.svelte.ts` modules for the browser. The `svelte` module itself is also the browser's, through an alias in the test configuration. There is still no DOM. A test that needs `$effect` is named `*.svelte.test.ts` and wraps it in `$effect.root`.

**Why** Vitest compiled them for a server, where `$state` is a plain field. In the app an object kept in `$state` comes back as a proxy that is not equal to the original. A refused stream compared the two, never reported its error and stayed on Loading, while its test passed. The server's `untrack` tracks: an effect that must run once ran again for each change it made, and a session test never ended. Svelte's reactive collections still come from the server build, because the browser build needs a `window`.

**Where** `windows/src/lib/clientEnvironment.ts`, `windows/vite.config.ts`.

**Tests** `windows/src/lib/channelNumber.test.ts`, `windows/src/lib/nearby.test.ts`, `windows/src/lib/playerRecovery.test.ts`, `windows/src/lib/syncSession.test.ts`, `windows/src/lib/video.svelte.test.ts`, `windows/src/lib/widevine.test.ts`.

**Evidence** With the faulty comparison put back, "is told while it is still the one asked for" fails in this environment and passes in the default one.

**Revisit** Revisit if component tests bring a DOM, or if Vitest selects the browser build on its own.
