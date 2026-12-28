# DEC-20261226-111a87 What screens say and list

**Kind** Rule

**Status** active

**Who** The user asked for a full pass on every screen on every device, and for changes until two reviewers score each one at least 9.5 out of 10, lowered to 9 near the end. The rules here are agent choices made during that pass, not user requirements.

**When** 2026-12-26

**What** These rules hold on every screen of the kind they name.

- A source that lists an ID twice keeps the first entry only.
- In Multi-view the next channel goes to the tile clicked, else to the first empty tile, else to the one heard.
- Search shows each program once per channel, at its nearest airing. Show all lists every airing.
- A fallback feed keeps the name, number and guide of its row, and its favorite.
- Without a program, the channel's name is the title and the line above does not repeat it.
- If the small channel list leaves no channel, Home, Live and Sources offer every channel. The setting stays on by default.
- Lists that are still loading say Loading instead of counting zero.
- A stream that stopped shows no Live or playing mark. It offers no pause, seek, track, Record or Sync control until a retry or another choice. Stopping a recording stays possible.
- A channel refused while another one plays leaves that one alone, with its controls and marks. A message names the refused channel, and zapping goes on from it until something plays, the channel already playing included. Its message leaves with it.
- A screen that does not show the failed channel names it in the message, and says it again if the same channel fails again.
- If nothing plays any more, the refused channel takes the screen, so that its name, its guide, the error and Retry agree. Retry asks for its stream again. On a computer, the empty preview offers it too.
- A failure that arrives after another stream was opened, or after Stop, is ignored.
- Stop, and any later choice, forgets the digits typed before it.
- Removing a source stops what plays from it and what was asked of it. Changing its settings drops what was asked.
- The message about trying another feed goes away as soon as that feed is refused.
- Audio menus use the names viewers know: AAC, Dolby Digital Plus, 5.1.
- App copy uses American spelling.

**Why** Two entries with one ID stop the interface from starting. An empty or zero count during loading reads as a broken source.

**Where** `windows/src/lib/FilteredOut.svelte`, `windows/src/lib/Highlights.svelte`, `windows/src/lib/HomeView.svelte`, `windows/src/lib/LiveDetails.svelte`, `windows/src/lib/LiveView.svelte`, `windows/src/lib/MultiView.svelte`, `windows/src/lib/PlayerScreen.svelte`, `windows/src/lib/SearchPalette.svelte`, `windows/src/lib/SettingsDialog.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/TrackMenus.svelte`, `windows/src/lib/WidevineDialog.svelte`, `windows/src/lib/errors.ts`, `windows/src/lib/fr.ts`, `windows/src/lib/homeFeed.svelte.ts`, `windows/src/lib/playPrompt.svelte.ts`, `windows/src/lib/player.svelte.ts`, `windows/src/lib/programmeMenu.ts`, `windows/src/lib/recordings.ts`, `windows/src/lib/searcher.svelte.ts`, `windows/src/lib/store.svelte.ts`, `windows/src/lib/sync.svelte.ts`, `windows/src/lib/theme.ts`, `windows/src/lib/tilesState.svelte.ts`, `windows/src/lib/titleInfo.ts`, `windows/src/lib/titlePage.svelte.ts`, `windows/src/lib/tracks.ts`, `windows/src/phone/PhoneBrowse.svelte`, `windows/src/phone/PhoneChannelRow.svelte`, `windows/src/phone/PhoneFullscreen.svelte`, `windows/src/phone/PhoneGuide.svelte`, `windows/src/phone/PhoneLive.svelte`, `windows/src/phone/PhoneSettings.svelte`, `windows/src/phone/PhoneShell.svelte`, `windows/src/tv/TvBrowse.svelte`, `windows/src/tv/TvChannelCard.svelte`, `windows/src/tv/TvLive.svelte`, `windows/src/tv/TvPlayer.svelte`, `windows/src/tv/TvRail.svelte`, `windows/src/tv/TvSearch.svelte`.

**Tests** `windows/src/lib/playPrompt.test.ts`, `windows/src/lib/playerRecovery.test.ts`, `windows/src/lib/programmeMenu.test.ts`, `windows/src/lib/recordings.test.ts`, `windows/src/lib/reducedCatalog.test.ts`, `windows/src/lib/searcher.svelte.test.ts`, `windows/src/lib/theme.test.ts`, `windows/src/lib/tilesState.test.ts`, `windows/src/lib/titleInfo.test.ts`, `windows/src/lib/titlePage.test.ts`, `windows/src/lib/tracks.test.ts`.

**Evidence** Recordings of every screen on desktop, phone and TV, and of the Android builds in emulators, reviewed by the agent and by a second model.

**Revisit** Revisit if panels start to use one ID for different titles, or if the small channel list changes its filter.
