# DEC-20261219-18331f Raw errors become a cause and something to try

**Kind** Rule

**Status** active

**Who** Guillaume Marchand in the fourth and fifth feature lots. The maintainer added the plugin prompt and protected-content cases.

**When** 2026-11-07

**What** errors.ts maps raw messages from the core, mpv, Media3 and the network to a translated cause and something to try, and passes unknown messages through unchanged. A plugin waiting for the viewer (a prompt object) and an encrypted stream while protected content is off are recognised as their own cases rather than shown as errors.

**Why** feacf24 lists errors explained with Retry, and 192e487 keeps core errors in English so the interface can translate them. 60299f2 makes a plugin's sign-in request an object so the page can tell it from a failure.

**Where** `windows/src/lib/errors.ts#friendly` `windows/src/lib/errors.ts#promptOf` `windows/src/lib/errors.ts#errorText`

**Tests** `windows/src/lib/errors.test.ts` covers French output, pass-through of unknown text, prompts and the protected-content case.

**Evidence** feacf24 (2026-11-07) "Lot 4": readable errors. 192e487 (2026-11-07) core errors in English, translated by the interface. 60299f2 (2026-11-24) plugin prompts sent as an object. 8470585 (2026-11-26) the protected "off" error.

**Revisit** If the core starts returning structured error codes, which would replace the pattern list.
