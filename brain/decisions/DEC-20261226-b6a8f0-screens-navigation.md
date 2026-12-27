# DEC-20261226-b6a8f0 Focus and layout across screens

**Kind** Rule

**Status** active

**Who** The user asked for a full pass on every screen on every device, and for changes until two reviewers score each one at least 9.5 out of 10, lowered to 9 near the end. The rules here are agent choices made during that pass, not user requirements.

**When** 2026-12-26

**What** These rules hold on every screen of the kind they name.

- On a phone held sideways, the tabs form a rail on the left. Title pages shorten their banner so that Play stays above the mini player.
- Opening the phone's mini player closes the pages above it and shows what already plays, without tuning again.
- The Watch together card docks into the page or the player instead of floating over controls. On phone pages without a player it floats at the bottom, above the mini player, and short messages go to the top while it is there, or below the reminders. A phone less than 700 px high keeps it folded until it is tapped, docked or not, and folds it again while a reminder and a message share the page. On a phone, lists and pages keep room to scroll their last row above it, as high as it is open or folded. On a phone on its side it sits beside the mini player instead. A screen without tabs keeps the same room, above the mini player or the edge. On a computer it does not float over pages: where the page does not dock it, it is a row at the foot of the window, a thin line once folded, and short messages come above it and above the program chosen in the guide. An error over a full-screen picture stays beside it.
- A dialog puts the focus on its first useful control and opens scrolled to the top.
- The clear button of a field stays visible and works in one press, but Tab skips it.
- On TV, vertical movement stays in the content. Only Left reaches the rail. Adding a first source keeps the focus on its form and result.
- On a computer, Enter and Space press the button the keyboard reached. After a click they stay shortcuts of the screen.
- On TV, a stopped film has no seek bar and closes its track menu, and Retry takes the focus. On a phone, the same failure closes the track sheet and leaves Back, Try again and the next episode.
- On a computer, the player's bars stay 8 seconds for the keyboard and 2.5 for the mouse. They leave without the focus, so that no key presses a hidden button. Tab goes on from the same place.
- The seek bar is a slider: Enter and Space do not press it, and Home returns to the start.
- Giving up on a channel asked for over a film returns to the film in the mini player.
- A stream that ended keeps the player until its successor plays. If that successor is refused, the player names it and offers Retry. If the viewer gives up on it, a channel says why it ended and a film leaves the player.
- Retry on a film goes on from where it broke off.
- On TV, Up and Down leave a stopped channel for its neighbour, because its only row of buttons needs neither.
- Everything opened from something kept on screen (Retry, Feeds, the automatic fallback, a reopened Multi-view, a series page) asks for its address through one place in the store. That place takes the source as it is now, waits for its list, and refuses what is gone or locked. It checks again once the provider answers, and drops an answer about an earlier account or entry. The app's own attempts after a lost signal go through it too.
- A tile of Multi-view given another channel stops the one before it at once, and asks for the address only once its native player is free. What that player says about an earlier channel is ignored.
- An episode's address belongs to a list. A refusal, a catalogue refresh or a newer list of the same series drops it.
- A guest's choice comes before the host's, whichever was asked for first. While it opens, the host waits. If it plays, the guest leaves the sync. If it is refused or given up, the guest is back on what the host shows now. The reason it was refused stays in a message while the host's channel opens. It is said for that request only: not after another one, nor in a session joined later.
- The address of a channel that comes through a host is asked for each time it is opened, and refused once the host no longer offers it. When the host stops offering it, the player keeps it 5 seconds, because a host changing channel withdraws it for a moment.
- A tile opened again for sharing plays on until its shared stream is found, and keeps the old one if there is none.
- A channel that comes through a host cannot be a favorite, moved to a device or hidden, and its programs have no reminder: it is not in the guest's sources.
- A guest without sources gets the player in Live, with **Add a source** beside it.
- On TV, the Watch together card is for reading. Its actions are in the player's **More** panel, where the remote reaches them, and the card leaves while a panel is open and has no buttons.
- A channel that only comes through a host leaves with the session. The answer to a channel opened again for sharing is dropped if the session, the player or the choice changed meanwhile.
- A choice that needs protected content turned on cancels the one still opening, like any other choice.
- What the app opens for a host says so. It is not the guest's choice, including when the app opens it again after a lost signal, and its sign-in or protected content window closes once the host shows something else, the guest goes their own way or the session ends.
- On a phone's channel page the session card is part of the page, under the picture, or over the channels when the phone is on its side. It covers neither the picture nor its error. When the height is short, the picture shrinks before the list loses its last whole channel.
- A host's channel that is refused, or whose sign-in is given up, can be retried from the session, whether or not another one plays. The card and the TV panel give the reason, and no message repeats it.
- In Multi-view, the Watch together card is in the side column while that is open. A menu, a list or a sheet, the phone's lock and any TV layer the remote cannot leave each hold the screen through `player.reserve()`. The floating card and reminders wait until the last one lets go. A reminder over a full-screen player takes the place of the card.
- A session ends only when the user stops or leaves it. Joining another one is not offered before that.
- Leaving, stopping or canceling holds even against an answer on its way: nothing a finished session still sends reaches the next one.
- What was refused for the host or stopped playing, its error and its Retry end once the host moves on, the guest goes their own way or the session ends.
- A channel the host no longer passes on stops without what is opening in its place, whoever asked for it.
- A reminder is offered until its program ends. Watch looks for the channel in every source before anything changes: what plays goes on if the channel is gone, locked or protected. An answer that may change (sources still loading, the parental PIN) shows in the reminder, which stays. A message ends the others. It counts as set until it is answered, so it fires once. A protected one takes the path of any protected choice, and is looked at again once protected content is on.
- On TV, Up reaches a reminder when nothing else lies that way, past the walls of a screen (`data-focus-above`). Answering it gives the focus back.
- Retry on the channel the host shows is made for the host, whoever opened that channel first. It is given up when the host moves on or the session ends. So is a sign-in that a dropped stream asks for by itself, even if the session was over before the first attempt: the player then says that the provider wants a sign-in, and Retry opens it.
- A host's channel being tuned again after a lost signal gives way as soon as the next one is refused: that one takes its place, with its reason and its Retry, and a late answer for the old one changes nothing. What the app opens again by itself, after a lost signal, a sign-in that signal led to, on another feed or to be shared, never clears why the host's channel was refused, nor the place in the list that Next goes on from. Retried by hand, it is the guest's choice like any other. When the session ends, a channel from the guest's own sources goes on being tuned again as long as nothing has to be asked, since a lost network ends the session and the signal together.
- Retry on a channel the host has left does nothing: what the host shows is on its way. The check is made when it is pressed, so no answer still due can bring the old channel back. When the session ends, a channel opened for it that has stopped leaves the player.
- When the picture in view offers Retry for the host's channel, the session card does not offer it again.
- While the player loads, the Live mark stays out, and a guest reads that it is catching up with the host.
- A tile too narrow for its sound button and its name keeps the name. A click on the tile gives it the sound.
- Picking a program acts by the clock its label was drawn with, which turns over on the minute.
- The full screen names the channel in the picture. The one being opened is said in a message.
- A phone shows one reminder at a time, with the number of those that follow. The page moves down for it, so Back, Search and the tabs stay free, and on its side the tabs keep their place. The lowest phones give it the room of the filters while something plays. On its side it also keeps the session folded until it is tapped: no button of the player is covered unasked. Once the stream has stopped, the folded session goes to the bottom, clear of the error.
- A refused channel that takes the place of a dead one is there to be tried again. It counts neither as a choice nor as what this app plays.
- Search keeps every airing it found and chooses by the clock which one stands for a program. The selection and the focus stay on their row.
- Enter acts on the results of what is typed. If they are not there yet it waits for them, and is forgotten if the query changes, the search closes, even for a moment, or a row is chosen. A click or a press on a row opens that row.
- A long list of results comes 400 at a time, and the button that brings more says how many. Another query starts from the short list. Airings are sorted by time before the list is cut, and those of the short list stay in it.
- A message over a full-screen player goes to the bottom, over the controls, when a reminder or the sync card has the top. On TV, where it does not cover the card, it moves aside.
- A menu about something that changes while it is open is given as a function. On TV the focus follows its entry, and the menu closes when that entry goes. The phone's track sheet and the TV's track panels close when something else plays.
- Closing the TV player puts the focus back on what opened it.
- On TV, Home and the rail open a menu of the session. Outside the player, its label shows only while something is to be done or said.
- A menu or a swap of Multi-view closes when its grid changes.
- While a window or a menu is open on a computer, the keys of the page under it wait (`covered()`). Search holds Tab, Esc and the arrows wherever its focus is, and Ctrl+1 to Ctrl+6 leave it for another page. Another window keeps them, so that a question is not left behind.
- A list keeps its selected row in view when it gets shorter, if the row was in view before. A list scrolled away stays where it is.
- A window less than 420 px high, which is the smallest one from 125%, folds the session to its line until it is opened by hand. In the player, a reminder takes the place of the title, an error has its own line under the buttons, and a tile too small for its message keeps Retry, with the message in More. The controls over the small picture take the pointer only where a button is, so they never cover its Retry.
- The same goes for a window less than 680 px wide, which is a tall one at 200%: a page moves down for a reminder, one at a time, and a short message takes the place of the session for a moment. Main falls back to equal tiles where the small ones could not hold Retry.
- The wheel turns the volume over the picture only: not over a list, a menu or a text that scrolls, nor for a swipe more sideways than not.
- The category list over the channels has the keys while it is open: the arrows move in it, T or Escape closes it, and it closes when Tab goes past it. Search, Help and menus come before it.
- The list also closes when a film takes the full screen, or it would keep the player's keys.
- In the guide, Page Up, Page Down, Earlier, Later and Now take the keyboard's selection along: the arrows and Enter go on from the hours shown. After a click, all of them start from the program clicked. A selection whose channel a filter hides is dropped.
- Enter or a double-click on a finished program without a replay does nothing. It does not switch to the channel.
- On a low phone held sideways, a reminder and the mini player leave one row to the page. A filter in use then takes the place of the title.
- A list with nothing in it says why everywhere: in the place of the picture when only the logos show, else beside it.
- When a reminder comes in a small window, the session folds to its line unless opened by hand again, and the guide gives the room of its day buttons, so a whole row stays. Four tiles stay two by two rather than become too narrow for a name.
- A right-click menu gives the focus back to where it was opened, by Escape, Tab or a choice. Tab never leaves it for what is behind.
- The selected program comes into view when it is selected. A window that gets smaller keeps it there only if it was still in view.
- A tile that cannot play keeps Retry in view whatever its size: the message above it scrolls, in smaller text when the tile is small.
- A phone without a source offers to join a sync from its first page.
- A window that a panel needs first, such as a sign-in asked by its Retry, shows alone. The panel comes back after it.
- If something else is opening when a film or episode ends, it takes the place, not the next episode.
- Play from the start and Start over are choices of their own: they cancel one still opening.
- A step to the next or previous channel starts from the one last asked for, opened or not.
- A retry and the next episode keep the presentation: full screen, reduced, or in the mini player's window. Only a pick opens full screen.
- What is being opened takes the place of the error or refusal before it.
- An episode is remembered by its identity and what the Continue row shows, never with its address.
- Episodes follow their numbers, whatever order the provider lists them in.
- A series page offers the episode watched most recently if it is in progress, then the one after the last watched, then the first not watched.
- The phone and the TV say a refusal in a message each time it happens, and that message leaves when something plays.
- What takes more than half a second to open is named in a message, unless the place it opens in already says it. A mini player window that waits or has stopped says so without the mouse over it.
- A control that is busy or unavailable keeps the focus with `aria-disabled` and ignores the press.
- Touch targets measure at least 44 px on phones.

**Why** A bottom bar takes a quarter of a sideways phone. A disabled or removed button drops the focus to the page, where the next letter or arrow acts on the player.

**Where** `windows/src/tv/tv.css`, `windows/src/lib/wheel.ts`, `windows/src/lib/SearchPalette.svelte`, `windows/src/lib/searcher.svelte.ts`, `windows/src/lib/guideActions.ts`, `windows/src/tv/TvGuide.svelte`, `windows/src/App.svelte`, `windows/src/PipView.svelte`, `windows/src/lib/episodeOrder.ts`, `windows/src/lib/NearbyDialog.svelte`, `windows/src/lib/nearby.svelte.ts`, `windows/src/lib/SeriesView.svelte`, `windows/src/lib/MoviesView.svelte`, `windows/src/lib/LiveDetails.svelte`, `windows/src/lib/PlayPromptDialog.svelte`, `windows/src/lib/titlePage.svelte.ts`, `windows/src/lib/tilesState.svelte.ts`, `windows/src/lib/playPrompt.svelte.ts`, `windows/src/lib/store.svelte.ts`, `windows/src/lib/AddSource.svelte`, `windows/src/lib/ChannelPicker.svelte`, `windows/src/lib/GuideView.svelte`, `windows/src/lib/LiveView.svelte`, `windows/src/lib/Modal.svelte`, `windows/src/lib/PlayerScreen.svelte`, `windows/src/lib/Plugins.svelte`, `windows/src/lib/SourceInput.svelte`, `windows/src/lib/SyncCard.svelte`, `windows/src/lib/ReminderBanner.svelte`, `windows/src/lib/reminders.svelte.ts`, `windows/src/lib/library.svelte.ts`, `windows/src/lib/Menu.svelte`, `windows/src/lib/menuState.svelte.ts`, `windows/src/tv/TvMenu.svelte`, `windows/src/lib/sync.ts`, `windows/src/lib/sync.svelte.ts`, `windows/src/lib/DesktopShell.svelte`, `windows/src/lib/MultiView.svelte`, `windows/src/lib/widevine.svelte.ts`, `windows/src/lib/Unlock.svelte`, `windows/src/lib/dialogs.svelte.ts`, `windows/src/lib/nav.svelte.ts`, `windows/src/lib/player.svelte.ts`, `windows/src/lib/video.svelte.ts`, `windows/src/phone/PhoneChips.svelte`, `windows/src/phone/PhoneFullscreen.svelte`, `windows/src/phone/PhoneMini.svelte`, `windows/src/phone/PhonePage.svelte`, `windows/src/phone/PhoneShell.svelte`, `windows/src/phone/PhoneTitle.svelte`, `windows/src/phone/PhoneWatch.svelte`, `windows/src/phone/state.svelte.ts`, `windows/src/tv/TvHome.svelte`, `windows/src/tv/TvLive.svelte`, `windows/src/tv/TvPlayer.svelte`, `windows/src/tv/TvRail.svelte`, `windows/src/tv/TvSearch.svelte`, `windows/src/tv/TvSettings.svelte`, `windows/src/tv/TvShell.svelte`, `windows/src/tv/focus.ts`, `windows/src/tv/state.svelte.ts`.

**Tests** `windows/scripts/check-desktop-keys.py`, `windows/scripts/check-phone-reminder.py`, `windows/src/lib/wheel.test.ts`, `windows/src/lib/searcher.svelte.test.ts`, `windows/src/lib/playerEdge.svelte.test.ts`, `windows/src/lib/programmeMenu.test.ts`, `windows/src/lib/episodeOrder.test.ts`, `windows/src/lib/nearby.test.ts`, `windows/src/lib/takeover.test.ts`, `windows/src/lib/syncSession.test.ts`, `windows/src/lib/tilesState.test.ts`, `windows/src/lib/titlePage.test.ts`, `windows/src/lib/dialogs.test.ts`, `windows/src/lib/nav.test.ts`, `windows/src/lib/playerRecovery.test.ts`, `windows/src/lib/playerTracks.test.ts`, `windows/src/lib/reminders.test.ts`, `windows/src/lib/video.svelte.test.ts`, `windows/src/phone/state.test.ts`, `windows/src/tv/focus.test.ts`, `windows/src/tv/syncMenu.test.ts`, `windows/src/tv/sourcesFocus.test.ts`.

**Evidence** Recordings of every screen on desktop, phone and TV, and of the Android builds in emulators, reviewed by the agent and by a second model.

**Revisit** Revisit if a phone gains a second column in portrait, or if the TV rail gets another entrance.
