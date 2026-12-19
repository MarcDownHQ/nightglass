# DEC-20261219-43de7f The TV join code is typed with phone-keypad letters

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-install branch (#89).

**When** 2026-12-13

**What** On TV, a watch-party code is entered as its seven digits and then each word from the app's word lists. For the words, each number key stands for any of the letters printed on it (2 for abc, up to 9 for wxyz), the candidate list narrows with each key, and letters from a physical keyboard also match. If the word lists cannot be loaded, the dialog falls back to manual entry.

**Why** A remote has number keys but no letters, and choosing each letter on an on-screen keyboard is slow. Because the words come from fixed lists, a few key presses usually leave one candidate to pick.

**Where** `windows/src/tv/joinPad.ts#matches` `windows/src/tv/joinPad.ts#letters` `windows/src/tv/TvJoin.svelte`

**Tests** `windows/src/tv/joinPad.test.ts` checks narrowing by keys, ambiguous prefixes, keyboard letters and impossible prefixes.

**Evidence** 67ec370 (2026-12-13) "improve TV controls" added joinPad, its test and TvJoin, with the body "add remote-friendly source selection and sync entry". CHANGELOG 0.16.0: "Enter the seven digits, then use the remote's number keys or the on-screen keypad to find each word."

**Revisit** If the join code format changes or stops using fixed word lists.
