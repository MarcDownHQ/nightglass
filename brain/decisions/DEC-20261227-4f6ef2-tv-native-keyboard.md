# DEC-20261227-4f6ef2 Android TV opens the system keyboard first

**Kind** Rule

**Status** superseded

**Who** The maintainer asked for the native keyboard by default and the Nightglass keyboard as a fallback after a viewer reported trouble with dictation. The agent chose the timeout and focus behavior.

**When** 2026-12-27

**What** In the Android TV interface, opening Search or pressing OK to edit a field focuses an editable input and requests the system keyboard. Dismissing it, moving out of the input or waiting 1.8 seconds without a visibility signal reveals the Nightglass grid. The same input keeps the text and caret. It becomes read-only until OK requests the native keyboard again. TV mode on computers keeps its existing grid. The grid wraps in both directions, keeps the column through wide keys and supports physical typing. Search retains Results. Server fields retain the protocol switch and other URL fields retain the HTTP and HTTPS shortcuts.

**Why** Android can offer the keyboard and microphone the viewer already uses. Some boxes have no usable keyboard. The wait allows for the native bridge's one second of retries and startup delay. Restore the grid before handling vertical arrows so Down reaches a key even while the system keyboard is starting. Android WebView can consume OK on editable inputs, so passing through the field after dismissal must leave it read-only.

**Where** `windows/src/tv/TvEntry.svelte#onkeydown` `windows/src/tv/TvKeyboard.svelte` `windows/src/tv/TvSearch.svelte` `windows/src/tv/wrapKeys.ts` `windows/src/tv/focus.ts#startFocus` `windows/src/tv/TvShell.svelte#onedit` `windows/src/lib/device.svelte.ts#showKeyboard` `windows/src-tauri/src/mobile.rs#show_keyboard` `windows/src-tauri/src/lib.rs#show_keyboard` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#showKeyboard` `windows/src/lib/fr.ts`

**Tests** `windows/scripts/check-tv-search.py` `windows/scripts/check-source-controls.py` `windows/src/lib/i18n.test.ts`

**Evidence** The built app tests simulate floating, docked and missing keyboards, reuse the same search after dismissal, and exercise password masking, address editing and remote navigation. Microphone support depends on the system keyboard and the remote.

**Revisit** If a slow keyboard misses the timeout or dismissal does not report a visibility change.

**Supersedes** DEC-20261219-6c0393 DEC-20261223-913130
