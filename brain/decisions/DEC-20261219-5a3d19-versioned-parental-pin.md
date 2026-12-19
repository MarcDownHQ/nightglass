# DEC-20261219-5a3d19 Versioned parental pin

**Kind** ADR

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Keep the category lock and session unlock. Store a v1 PBKDF2-HMAC-SHA256 verifier with a random 16-byte salt and 600,000 iterations. Upgrade legacy hashes on successful entry. After five failures, persist a 30-second delay, doubling to five minutes. Reset on success or replacement.

**Why** Slow, salted verification makes guesses costlier. A shared pause covers the title bar and category controls. This remains a convenience lock for a shared screen because local settings can be edited.

**Where** `windows/src/lib/pin.ts` `windows/src/lib/parental.ts` `windows/src/lib/OrganizeDialog.svelte` `windows/src/lib/library.svelte.ts` `windows/src/lib/TitleBar.svelte` `windows/src/lib/fr.ts`

**Tests** `windows/src/lib/pin.test.ts` exercises migration, random salts, wrong guesses, cooldowns and concurrent verification, malformed preferences and overlapping PIN changes.

**Evidence** The maintainer approved migration and throttling on 2026-12-19. Codex selected the Web Crypto parameters from OWASP password storage guidance.

**Revisit** If low-end devices cannot handle the derivation or stronger isolation becomes a requirement.

**Alternatives** Argon2id would need a native implementation or an extra WebAssembly dependency.

**Consequences** The first successful entry replaces the previous verifier. Older clients cannot read the upgraded format.

**Supersedes** DEC-20261219-28efa7
