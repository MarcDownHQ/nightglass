# DEC-20261219-6c0393 TV text fields use the app's own keyboard

**Kind** Rule

**Status** superseded

**Who** The maintainer, on the ui-pass branch (#84). The viewer requested four-way wrapping and URL shortcuts on 2026-12-19. The implementation uses a Results button to keep matches reachable.

**When** 2026-12-13

**What** On Android, the TV interface makes a focused text field read-only and opens its own on-screen keyboard when OK is pressed in it. The set's keyboard opens from the entry above the keys (DEC-20261223-913130). Search has its own letter grid beside the results, and a physical keyboard types straight into it. Both keyboards wrap across rows and between top and bottom, retaining the column through wide keys. Results opens the list of matches. Provider server fields use the protocol toggle in DEC-20261219-58ab3d. Other URL fields offer HTTP and HTTPS shortcuts that keep the address after the scheme.

**Why** A set's own keyboard cannot be counted on: many boxes show none for a field in a web page, which would leave a remote user unable to type. Keeping the field read-only stops OK from asking the system for that keyboard.

**Where** `windows/src/tv/TvKeyboard.svelte` `windows/src/tv/wrapKeys.ts` `windows/src/tv/TvSearch.svelte` `windows/src/tv/focus.ts#startFocus` `windows/src/tv/TvShell.svelte#onedit`

**Tests** `windows/scripts/check-source-controls.py` and `windows/scripts/check-tv-search.py` exercise wrapping, URL editing and results access.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" added TvKeyboard, TvSearch and the tv-edit event. CHANGELOG 0.15.0: "Text fields have an on-screen keyboard."

**Revisit** If every supported box has a system keyboard that works with a remote.
