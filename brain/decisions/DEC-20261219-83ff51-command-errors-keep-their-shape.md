# DEC-20261219-83ff51 Command errors stay text except for actionable failures

**Kind** Rule

**Status** active

**Who** The maintainer, on the contract-0.4 and widevine-contract branches.

**When** 2026-11-24

**What** Commands fail with plain text, except when a provider waits for the viewer, which fails with `{ prompt }`, and when a protected stream waits for the setting, which fails with `{ protected: "off" }`.

**Why** 60299f2: the Sources screen shows the sign-in link and code with a Retry button and retries on its own, while other errors stay text so the page reads them as before. The brain notes that converting a prompt to text loses the retry path.

**Where** `windows/src-tauri/src/lib.rs#Failure`

**Tests** a_prompt_reaches_the_page_as_an_object_other_errors_as_text and protected_content_off_reaches_the_page_as_an_object in `windows/src-tauri/src/lib.rs`, and `windows/src/lib/errors.test.ts`.

**Evidence** 60299f2 (2026-11-24) "la demande de connexion d'un plugin, avec son lien et son code" (a plugin's sign-in request with its link and code). 6b34340 (2026-11-26) added the protected content failure.

**Revisit** If a third structured failure appears.
