# DEC-20261219-5d1d4c Phone pages stack over tabs that keep their place

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass (#84) and ux-handoff (#92) branches.

**When** 2026-12-13

**What** The phone interface has bottom tabs whose screens stay as they were left, with their category and scroll position. Title pages, search and forms stack above the tabs, and channel actions and track choices slide up as bottom sheets. Android's Back closes one thing at a time: a shared dialog by Escape, then unlocked controls, the sheet, full screen, the top page, the player page, the library tab, then the active tab back to Home. At Home, DEC-20261219-50a820 applies.

**Why** A phone is used with one thumb on a single column, so returning from a movie or episode page must land exactly where the viewer was, and the system Back gesture must undo one step at a time instead of leaving the app.

**Where** `windows/src/phone/PhoneShell.svelte#back` `windows/src/phone/state.svelte.ts#Phone.back` `windows/src/phone/state.svelte.ts#Phone.pop` `windows/src/phone/PhonePage.svelte` `windows/src/phone/PhoneTopBar.svelte` `windows/src/phone/PhoneSheet.svelte`

**Tests** `windows/scripts/check-exit-updates.py` checks returning from Settings. The Back order in `windows/src/phone/state.svelte.ts` carries the rule.

**Evidence** 5e888e5 (2026-12-13) "Add touch navigation, browsing and playback for phones". 6bd4749 (2026-12-13) "handle system bars, rotation, playback and Back". 62a1793 (2026-12-13) "Keep phone playback and source forms consistent across navigation". CHANGELOG 0.17.0 moved Search and My library to the bottom bar. brain/features/interfaces.md: the phone shell keeps tabs underneath detail pages.

**Revisit** If the phone interface gains a layout without bottom tabs, such as one for tablets.
