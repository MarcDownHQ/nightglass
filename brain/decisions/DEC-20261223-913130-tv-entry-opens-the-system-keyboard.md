# DEC-20261223-913130 The text entry on TV is a real field that OK opens for the set's keyboard

**Kind** Rule

**Status** superseded

**Who** A viewer reported that TV inputs were not real text, had no cursor and sent dictation to Google instead. The implementation keeps the app's keys as the default way to type.

**When** 2026-12-23

**What** The text above the keys in Search and in the on-screen keyboard is an input. On Android it is read-only until OK, which makes it editable and asks Android for its keyboard, with dictation when that keyboard offers it. It is read-only again when that keyboard closes or the focus leaves. The app's keys, a physical keyboard and the system keyboard all write at the caret. DEC-20261219-6c0393 still applies to every other field: OK opens the app's keyboard, which works on a box without one.

**Why** An assistant button only dictates into an app through the active input method, so a field that never connects to one cannot be dictated into. A WebView opens the keyboard when an editable field receives the focus from a key press, even in passing, and then keeps OK to itself, so a closed keyboard could not be opened again. `virtualkeyboardpolicy=manual` showed a keyboard with no connection to the field. A floating keyboard covers nothing, so Android reports its visibility and not only its height.

**Where** `windows/src/tv/TvEntry.svelte#edit` `windows/src/tv/TvKeyboard.svelte` `windows/src/tv/TvSearch.svelte` `windows/src/tv/wrapKeys.ts` `windows/src/lib/device.svelte.ts#showKeyboard` `windows/src-tauri/src/mobile.rs#show_keyboard` `windows/src-tauri/src/lib.rs#show_keyboard` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#showKeyboard`

**Tests** `windows/scripts/check-tv-search.py` and `windows/scripts/check-source-controls.py` check typing at the caret, the read-only state on Android and Backspace. `windows/src/lib/device.test.ts` checks the reported visibility. No automated check opens a system keyboard.

**Evidence** Android TV 14 emulator with Gboard and WebView 159: OK opened a connected keyboard with a microphone button, Back closed it, OK opened it again. Dictation itself needs a real remote and was not tested.

**Revisit** If a box connects its keyboard but shows none, or a WebView version opens a read-only field.
