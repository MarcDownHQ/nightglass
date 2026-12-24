# DEC-20261219-64f8c3 Explain macOS Keychain access before asking

**Kind** Rule

**Status** active

**Who** The maintainer, on the keychain-warning branch.

**When** 2026-12-18

**What** At launch the main window first checks the key with Keychain dialogs disabled. When access needs approval, Nightglass names the Keychain entry and explains the request before macOS asks, with Continue or Quit Nightglass. A failure offers Retry and leaves saved sources unchanged.

**Why** b66fcca explains Keychain access before macOS requests permission at launch. The warning says macOS may ask again after an update and that Nightglass never sees the Mac password. brain/architecture/storage.md describes the flow.

**Where** `windows/src/lib/keychain.ts#prepareKeychain`

**Tests** `windows/src/lib/keychain.test.ts` covers silent launches, consent, the French warning and retries.

**Evidence** b66fcca (2026-12-18) "Explain macOS Keychain access before requesting permission at launch". 29c14e6 (2026-12-18) tests. Merged in #106 with 56a7e3b, which documents the warning.

**Revisit** If macOS keeps access across signed updates.
