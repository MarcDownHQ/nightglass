# DEC-20261219-28efa7 A parental PIN hides locked categories

**Kind** Rule

**Status** superseded

**Who** Guillaume Marchand.

**When** 2026-11-07

**What** Locking a category requires a PIN, created on first use and asked at most once per session. Locked categories leave normal browsing until it is typed. Only a SHA-256 hash of the PIN is stored, in WebView storage, and removing the PIN unlocks every category.

**Why** unknown: 464da74 lists PIN parental control on categories without a reason for the design. The unsalted hash in local storage makes it a lock against casual use of a shared screen, not against someone who can read the app's storage.

**Where** `windows/src/lib/parental.ts#unlock` `windows/src/lib/parental.ts#removePin` `windows/src/lib/library.svelte.ts#Library.checkPin`

**Tests** No automated check. The flow lives in `windows/src/lib/parental.ts`.

**Evidence** 464da74 (2026-11-07) "Lot 3": parental control by PIN on categories.

**Revisit** If the lock must resist someone who can read the app's storage.
