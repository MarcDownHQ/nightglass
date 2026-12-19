# DEC-20261219-bc42f7 Only computers poll the Gamepad API

**Kind** Rule

**Status** active

**Who** Guillaume Marchand added the gamepad. The maintainer limited it to the focused window and to computers.

**When** 2026-11-07

**What** A standard-mapping gamepad is translated into the keys every screen already handles (D-pad as arrows, A as Enter, B as Escape) and held arrows repeat. It is polled only while the window has focus, and never on Android, in any interface.

**Why** d29cfe4 lets go of the pad while the window is unfocused because it belongs to whatever the viewer is playing. 8a3f3bf: activating the Gamepad API on Android can consume D-pad events from remotes classified as joysticks.

**Where** `windows/src/lib/gamepad.ts#startGamepad` `windows/src/lib/gamepad.ts#BUTTONS`

**Tests** `windows/src/lib/gamepad.test.ts` covers presses, repeats and focus loss.

**Evidence** feacf24 (2026-11-07) standard Xbox gamepad translated into keys. d29cfe4 (2026-12-08) let go of the pad while unfocused. 8a3f3bf (2026-12-17, #100) leave Bluetooth remote arrows to Android WebView.

**Revisit** If Android TV needs gamepad support that leaves remotes working.
