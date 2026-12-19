# DEC-20261219-58ab3d TV server protocol

**Kind** Rule

**Status** active

**Who** The viewer approved a visible HTTP and HTTPS toggle before provider server addresses on TV. The implementation keeps the keyboard shortcuts for fields that accept file paths.

**When** 2026-12-19

**What** Start a new server address with HTTPS. OK on the prefix switches the protocol and Right enters the address. Display the protocol from a visible saved value or pasted URL. Give the provider one complete URL or an empty draft. Keep protected values masked and keep the existing origin checks.

**Why** A two-choice control saves opening a menu or spelling punctuation with the remote. Selecting a protocol alone must leave a required address empty and a saved secret untouched.

**Where** `windows/src/lib/SourceInput.svelte` `windows/src/lib/fr.ts` `windows/src/tv/serverAddress.ts#serverAddress` `windows/src/tv/TvKeyboard.svelte`

**Tests** `windows/src/tv/serverAddress.test.ts` `windows/scripts/check-source-controls.py` `windows/src/lib/editSource.test.ts`

**Evidence** On 2026-12-19 the viewer suggested a prefix dropdown and accepted switching the choice directly with OK.

**Revisit** If a provider accepts additional server protocols.
