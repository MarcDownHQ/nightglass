# DEC-20261219-50a820 Confirm exit at Home

**Kind** Rule

**Status** active

**Who** The viewer requested a second Back press and a confirmation pill. The implementation uses a three-second window and applies it to Android phones and TV mode on computers as well as Android TV.

**When** 2026-12-19

**What** Back closes layers first. At Home, Back shows a brief message. A second press while the message is visible finishes the Android task or closes the computer's TV window. Other navigation, switching interfaces or leaving the app cancels confirmation.

**Why** A single press can be accidental while backing out of playback. A confirmed exit should remove Nightglass from Android Recents and release playback resources.

**Where** `windows/src/lib/device.svelte.ts#back` `windows/src/App.svelte` `windows/src/lib/fr.ts` `windows/src/tv/TvShell.svelte#leave` `windows/src/phone/PhoneShell.svelte#back` `windows/src-tauri/src/android.rs#android_exit` `windows/src-tauri/src/lib.rs` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#exitApp`

**Tests** `windows/src/lib/device.test.ts` covers the deadline and disarming. `windows/scripts/check-exit-updates.py` exercises the built interfaces with simulated native commands.

**Evidence** Viewer request on 2026-12-19 for Back at Home to fully close Nightglass after confirmation.

**Revisit** If an interface gains a separate exit action or background audio.
