# DEC-20261226-f88b5e Shared look and older WebViews

**Kind** Rule

**Status** active

**Who** The user asked for a full pass on every screen on every device, and for changes until two reviewers score each one at least 9.5 out of 10, lowered to 9 near the end. The rules here are agent choices made during that pass, not user requirements.

**When** 2026-12-26

**What** These rules hold on every screen of the kind they name.

- Lists that continue past an edge fade there, as far as there is more to scroll.
- The accent marks progress and selection. White marks remote focus only.
- The page builds for Chrome 105, and features newer than that need an `@supports` fallback.
- Android paints the window in the night color before the page loads and around the video.
- A picture crossfades into the next one instead of blinking through the background.
- A picture that failed to load is asked for again when the app or the network comes back, or when a source refreshes.

**Why** Android TVs keep the WebView they shipped with for years. The default build target dropped prefixes those versions need, which removed fades and centering.

**Where** `windows/scripts/build-icons.py`, `windows/src-tauri/gen/android/app/src/main/res/values-night/themes.xml`, `windows/src-tauri/gen/android/app/src/main/res/values/colors.xml`, `windows/src-tauri/gen/android/app/src/main/res/values/themes.xml`, `windows/src/App.svelte`, `windows/src/app.css`, `windows/src/assets/ng-icons.woff2`, `windows/src/lib/About.svelte`, `windows/src/lib/CategorySidebar.svelte`, `windows/src/lib/artwork.svelte.ts`, `windows/src/lib/ChannelLogo.svelte`, `windows/src/lib/ChannelNumberDialog.svelte`, `windows/src/lib/ContextMenu.svelte`, `windows/src/lib/ContinueHere.svelte`, `windows/src/lib/Crossfade.svelte`, `windows/src/lib/EditSource.svelte`, `windows/src/lib/EpgMatchDialog.svelte`, `windows/src/lib/GuideView.svelte`, `windows/src/lib/HelpDialog.svelte`, `windows/src/lib/HomeView.svelte`, `windows/src/lib/LiveDetails.svelte`, `windows/src/lib/LiveView.svelte`, `windows/src/lib/MovieDetail.svelte`, `windows/src/lib/MoviesView.svelte`, `windows/src/lib/NavRail.svelte`, `windows/src/lib/NearbyDialog.svelte`, `windows/src/lib/NeonTab.svelte`, `windows/src/lib/OrganizeDialog.svelte`, `windows/src/lib/PlayerScreen.svelte`, `windows/src/lib/Poster.svelte`, `windows/src/lib/PosterBrowser.svelte`, `windows/src/lib/PrivacyLink.svelte`, `windows/src/lib/ProgressLine.svelte`, `windows/src/lib/PromptDialog.svelte`, `windows/src/lib/RatingBadge.svelte`, `windows/src/lib/RatingControls.svelte`, `windows/src/lib/ReminderBanner.svelte`, `windows/src/lib/SeriesDetail.svelte`, `windows/src/lib/SeriesView.svelte`, `windows/src/lib/SignInPrompt.svelte`, `windows/src/lib/Support.svelte`, `windows/src/lib/TitleBar.svelte`, `windows/src/lib/VirtualList.svelte`, `windows/src/lib/Volume.svelte`, `windows/src/lib/channelMenu.ts`, `windows/src/lib/device.svelte.ts`, `windows/src/lib/fades.ts`, `windows/src/lib/guideActions.ts`, `windows/src/lib/library.svelte.ts`, `windows/src/lib/liveTabs.svelte.ts`, `windows/src/lib/pluginFiles.ts`, `windows/src/lib/sync.svelte.ts`, `windows/src/phone/PhoneFullscreen.svelte`, `windows/src/phone/PhoneGuide.svelte`, `windows/src/phone/PhoneHome.svelte`, `windows/src/phone/PhoneMoviePage.svelte`, `windows/src/phone/PhonePoster.svelte`, `windows/src/phone/PhoneSchedule.svelte`, `windows/src/phone/PhoneSearch.svelte`, `windows/src/phone/PhoneSeriesPage.svelte`, `windows/src/phone/PhoneSheet.svelte`, `windows/src/phone/PhoneSources.svelte`, `windows/src/phone/PhoneTopBar.svelte`, `windows/src/phone/phone.css`, `windows/src/tv/TvChannelCard.svelte`, `windows/src/tv/TvGuide.svelte`, `windows/src/tv/TvHandoff.svelte`, `windows/src/tv/TvJoin.svelte`, `windows/src/tv/TvKeyboard.svelte`, `windows/src/tv/TvMenu.svelte`, `windows/src/tv/TvMoviePage.svelte`, `windows/src/tv/TvPlayer.svelte`, `windows/src/tv/TvPosterCard.svelte`, `windows/src/tv/TvSeriesPage.svelte`, `windows/src/tv/TvSubtitleLookup.svelte`, `windows/src/tv/state.svelte.ts`, `windows/src/tv/tv.css`, `windows/vite.config.ts`.

**Tests** `windows/src/lib/artwork.svelte.test.ts`, `windows/src/lib/fades.test.ts`, `windows/src/lib/library.test.ts`, `windows/src/lib/pluginFiles.test.ts`.

**Evidence** Recordings of every screen on desktop, phone and TV, and of the Android builds in emulators, reviewed by the agent and by a second model.

**Revisit** Revisit when the oldest supported WebView passes Chrome 120.
