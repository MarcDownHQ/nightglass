# DEC-20261219-758aa1 Phone playback moves between a page, full screen and a mini player

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass (#84) and ux-handoff (#92) branches.

**When** 2026-12-13

**What** A channel picked on a phone opens a player page: the picture on top at its own aspect ratio, what is on, and the list it was picked from to zap through. Full screen turns to landscape in immersive mode, where a tap shows controls that hide by themselves, a double tap on either side seeks 10 seconds, a swipe down leaves and the controls can be locked. Leaving full screen returns live TV to its page and sends a film to the mini player above the tabs, which a tap reopens.

**Why** On a phone the video must share one narrow column with browsing, so it can be large, full screen or tucked away without stopping. The native video sits under the WebView, so the page paints the bars beside a picture of another shape rather than leaving an unpainted hole.

**Where** `windows/src/phone/PhoneWatch.svelte` `windows/src/phone/PhoneVideo.svelte` `windows/src/phone/PhoneFullscreen.svelte#tap` `windows/src/phone/PhoneMini.svelte` `windows/src/phone/state.svelte.ts#Phone.leaveFullscreen` `windows/src/phone/state.svelte.ts#Phone.watch`

**Tests** `windows/src/lib/playPrompt.test.ts` checks that the phone zap list keeps a received channel's source and that the player page stays open across competing requests and sign-in. Gestures and orientation have no automated check.

**Evidence** 5e888e5 (2026-12-13) "Add touch navigation, browsing and playback for phones". 62a1793 (2026-12-13) "Keep phone playback and source forms consistent across navigation". 3c80c3f (2026-12-14) and 33720c3 (2026-12-14) under ux-handoff. CHANGELOG 0.15.0 (bottom tabs, mini player, channel list beside or below the video) and 0.17.0 (minimize on-demand playback, double-tap to seek, lock the full-screen controls).

**Revisit** If Android picture-in-picture replaces the in-app mini player.
