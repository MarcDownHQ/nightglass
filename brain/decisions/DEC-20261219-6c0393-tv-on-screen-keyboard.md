# DEC-20261219-6c0393 TV text fields use the app's own keyboard

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** On Android, the TV interface makes a focused text field read-only and opens its own on-screen keyboard when OK is pressed in it. Search has its own letter grid beside the results, and a physical keyboard types straight into it. Left and Right stay with the caret while a field has text.

**Why** A set's own keyboard cannot be counted on: many boxes show none for a field in a web page, which would leave a remote user unable to type. Keeping the field read-only stops OK from asking the system for that keyboard.

**Where** `windows/src/tv/TvKeyboard.svelte` `windows/src/tv/TvSearch.svelte` `windows/src/tv/focus.ts#startFocus` `windows/src/tv/TvShell.svelte#onedit`

**Tests** No automated check. `windows/src/tv/TvShell.svelte` passes the Android flag to startFocus, which carries the rule.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" added TvKeyboard, TvSearch and the tv-edit event. CHANGELOG 0.15.0: "Text fields have an on-screen keyboard."

**Revisit** If Android TV WebViews reliably show the system keyboard for web fields.
