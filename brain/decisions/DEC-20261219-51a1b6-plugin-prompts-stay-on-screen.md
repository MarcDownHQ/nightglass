# DEC-20261219-51a1b6 A plugin's sign-in request stays on screen and retries

**Kind** Rule

**Status** active

**Who** The maintainer, on the contract-0.4, plugin-vod and widevine-contract branches.

**When** 2026-11-24

**What** When a plugin answers that the viewer must act elsewhere (message, address, code, retry delay), the Sources screen or the play prompt keeps it visible, asks again after the retry delay or on Retry, and starts playback as soon as the plugin answers. Cancelling or starting something else makes a late answer ignored.

**Why** 60299f2 shows the request with its link and code on the Sources screen and retries on its own. 4eb45f1 replaced a 15-second notification at play time with a window that keeps the request on screen the same way. f8fcdf2 ignores an answer that arrives after another choice.

**Where** `windows/src/lib/playPrompt.svelte.ts#PlayPrompt` `windows/src/lib/signIn.ts#retryLater` `windows/src/lib/store.svelte.ts#stillWanted` `windows/src/lib/PlayPromptDialog.svelte` `windows/src/lib/SignInPrompt.svelte`

**Tests** `windows/src/lib/playPrompt.test.ts` covers retries, cancellation, superseded selections and DRM after sign-in.

**Evidence** 60299f2 (2026-11-24) a plugin's sign-in request with its link and code. f8fcdf2 (2026-11-23) late film and episode answers ignored. 4eb45f1 (2026-11-26) the play-time prompt and automatic restart. f1669e4 (2026-11-26) tests.

**Revisit** If the contract lets a plugin announce that sign-in finished.
