# DEC-20261219-0c16d7 English strings are the translation keys

**Kind** Rule

**Status** superseded

**Who** Guillaume Marchand added the French interface and its coverage test. The maintainer kept the scheme for every later screen and shell.

**When** 2026-11-07

**What** Interface text is written in English in the code and passed to `t`, which looks it up in the French dictionary of fr.ts and falls back to the English text. Named `{placeholders}` survive translation, shortcut labels switch to macOS symbols, and the language follows the device unless one is chosen in Settings.

**Why** unknown: 192e487 introduces English keys and the French dictionary without stating why keys are English text rather than names. It shipped with a coverage test, which shows the intent that a French viewer never meets an untranslated string.

**Where** `windows/src/lib/i18n.svelte.ts#t` `windows/src/lib/i18n.svelte.ts#plural` `windows/src/lib/fr.ts#FR`

**Tests** `windows/src/lib/i18n.test.ts` scans the lib, phone and TV sources for literal keys and fails on a missing French entry or a changed placeholder.

**Evidence** 192e487 (2026-11-07) "Lot 5": French interface following Windows or chosen, with a translation coverage test. 48f9537 (2026-11-09) macOS shortcut symbols. 160118a (2026-12-13) localized dates through dateLocale. fr.ts has changed in 56 commits since.

**Revisit** When a third language is added, or a string needs context that an English key cannot carry.
