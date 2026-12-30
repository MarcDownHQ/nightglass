# DEC-20261230-4065cb Subtitles are white and outlined, with nothing behind them

**Kind** Rule

**Status** active

**Who** The user asked for the TV's subtitles to look as they do on desktop, white without a background, or for a setting. The agent chose the outline, kept Android's own caption style above it, applied the look to online subtitles everywhere and left the setting out.

**When** 2026-12-30

**What** On Android TV and phones, Media3 draws text subtitles in white with a black outline and no background, as mpv does by default. When captions are turned on in Android's accessibility settings, the style chosen there is used instead, background included. It is read when the app starts. Online subtitles, which the page draws on every platform, have the same outline and no background, and do not follow Android's setting, as before. Colors or a background that a subtitle file asks for are kept. Subtitles made of pictures cannot be restyled. There is no setting in Nightglass.

**Why** Media3 puts text on a black box unless Android's captions are on, and the page drew its own dark box, while mpv shows white letters with an outline of 1.65 for 720 of height. The outline keeps white text readable on a bright picture. A viewer who needs a box, another color or larger text already has them in Android, for every app.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#subtitleStyle` `windows/src/lib/OnlineCaptions.svelte`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/SubtitleStyleTest.kt`

**Evidence** On a Google TV emulator, the plugin's own player view drew SRT, ASS and MP4 text tracks and separate SRT and VTT files, before and after, over a picture half bright and half dark, and with a yellow style turned on in Android. mpv 0.40 drew the same SRT with its defaults. The online overlay was drawn in Chromium at TV and phone sizes. Closed captions, pictures and a real phone or TV were not tried.

**Revisit** If viewers ask for a size or a background without turning on Android's captions, or if online subtitles should follow Android's style too.
