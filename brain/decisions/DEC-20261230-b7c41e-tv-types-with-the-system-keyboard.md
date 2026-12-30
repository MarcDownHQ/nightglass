# DEC-20261230-b7c41e The TV types with the system keyboard, digits on top

**Kind** Rule

**Status** active

**Who** The viewer asked to drop the Nightglass keyboard, to have the system keyboard with its row of digits at once and at all times, and the same behavior in every text field. This ends the fallback grid the maintainer had asked for on 2026-12-27. The agent chose how the row is obtained, the read-only step and the search layout.

**When** 2026-12-30

**What** On Android TV every text field is typed into with the system keyboard, and Nightglass draws no letter grid on any device. Search opens it at once. Any other field is read-only until OK, so the arrows can pass over it. A field being edited shows the row of digits: it is made a password field for an instant and back, its text stays readable, and it loses its `inputmode`. The keyboard's arrows move the caret and never leave the field. Done closes the keyboard and does not send a form. Search goes to the first result, or stays in the field when there is none. A field stays editable while its keyboard is hidden or another window covers the page. OK opens the keyboard again. The page moves up when a floating keyboard would cover the field. Results sit under the search field in two columns, above the keyboard. The keypad for a sync code stays.

**Why** Gboard for TV has no setting for its digits and shows them for password fields only. Chromium keeps reporting a field that was a password as a visible password, except for `url` fields. The keyboard's Search key arrives as an Enter that is still composing, which the previous entry took for a request to open the grid. That entry also locked itself when the keyboard closed, so later text was lost.

**Where** `windows/src/tv/focus.ts#edit` `windows/src/tv/focus.ts#startFocus` `windows/src/tv/TvSearch.svelte` `windows/src/tv/TvSubtitleLookup.svelte` `windows/src/tv/TvShell.svelte` `windows/src/lib/SourceInput.svelte` `windows/src/lib/Modal.svelte` `windows/src/lib/JoinDialog.svelte` `windows/src/lib/device.svelte.ts#showKeyboard` `windows/src-tauri/src/mobile.rs#show_keyboard` `windows/src-tauri/src/lib.rs#show_keyboard` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#keyboardShown` `windows/src/lib/fr.ts`

**Tests** `windows/scripts/check-tv-search.py` `windows/scripts/check-source-controls.py` `windows/src/lib/i18n.test.ts`

**Evidence** Tried on 2026-12-30 with Gboard in a Google TV emulator (Android 16): search, source fields, password, plugin URL and sync code show the digits. Dictation was not tried. A keyboard may withhold its microphone and its suggestions from a password field. A box without a system keyboard can no longer type without a physical one, and neither can a computer in TV mode driven by a gamepad alone.

**Revisit** If Gboard offers a setting for its digits, if dictation is missing on a real set, or if a box turns out to have no keyboard.

**Supersedes** DEC-20261227-4f6ef2
