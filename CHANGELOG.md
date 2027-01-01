# Changelog

What changed for people using Nightglass. A release's section becomes its notes on GitHub.

## [Unreleased]

## [0.35.0] - 2027-01-01

### Added

- Nightglass now follows Thai device settings on computers, phones and TVs. Choose **ไทย** under **Settings → Language** to switch manually. Online subtitle searches list Thai first when available, and the plugin transfer page also supports Thai.
- On TV, Live can show its channels as tiles, one row for each favorites list and category, with the selected channel in full above. Tiles show the channel number and the favorite star. The buttons above the rows go straight to a category, and **See all** opens a long one in full. Press **Show as tiles** beside Search in Live to switch, and **Show as a list** to go back.
- On TV, Movies and Series can show their titles as rows of posters: what you left unfinished, My list, the latest, the well rated ones, each genre, then each category. The selected title appears in full above, with its summary and picture. **See all** opens a category with its filters. Press **Show as rows** beside Search to switch, and **Show as a grid** to go back.
- Each movie and series keeps the audio and subtitles you pick for it. A series set to its original audio with French subtitles opens the next episode the same way, whatever you picked on a channel or another movie since. When an episode lacks one of the two, the languages you last picked apply, as before.
- On Android TV and phones, **Connection report…** in Sources also tells when each video connection ended and why: cut by the server, refused, loaded to the end or closed by Nightglass. It still holds no address, account or title.

### Changed

- On TV, the top of Home takes much less room, so the next row always shows. Movies and series are sorted: the latest, the well rated ones, then one row per genre, starting with those you watch the most. Titles in your language come first when your provider says which they are.
- Pressing forward or back several times in a movie, an episode or a replay now moves the video once, when you stop pressing. The time shown follows each press. Your provider sees fewer connections, which matters when your account allows only one.

### Fixed

- On TV, Down no longer goes sideways or stays stuck in a row of posters on Home.
- Thai vowels and tone marks stay visible in programme and film titles on computers, phones and TVs. On small phones, the schedule tab and fullscreen playback controls have more room.

## [0.34.0] - 2026-12-31

### Added

- Movies and series can be filtered by genre, year and country, and sorted by **Recently added**, on computers, phones and TV. Filters add up with each other and with the minimum rating. They use what your provider says in its lists, its category names and its titles, so some titles may have no genre or year. The filters appear once your lists have been refreshed: press **Refresh** in Sources to have them at once.
- When an episode reaches its end credits, the player offers the next one. Press it to go on at once, or close it to watch the credits. On TV, OK plays it and Back closes it.
- On TV, the player controls have a **Stop** button next to Pause.

### Changed

- On TV, Back now stops the channel you are watching. Its sound no longer goes on after the picture is gone.

## [0.33.0] - 2026-12-30

### Changed

- On Android TV and phones, subtitles are white with a black outline and no longer sit on a black background, as on a computer. If you turned captions on in Android's accessibility settings, the style you chose there still applies. Online subtitles lose their dark background on every device.
- Android lists every live channel from the first load, like a computer. The **Small channel list** setting is gone: it hid every channel of a provider that names its categories another way, and showing them loaded the whole source again. If your list is still short after the update, press **Refresh** in Sources.
- On TV, every text field uses the system keyboard, with its digits always on top, and the Nightglass keyboard is gone. Search shows its results in two columns above it, and the keyboard's search key goes to the first one. In TV mode on a computer, type with a physical keyboard.
- On TV, source fields have their own buttons to show a password and to clear the field.

### Fixed

- On TV, the keyboard's search key no longer opens a second keyboard over the first, and text that arrives after the keyboard closed is no longer lost.

## [0.32.0] - 2026-12-30

### Added

- **Connection report…** in Sources saves the latest requests to your providers and how they ended, to send when one refuses you. It holds no address, account or title.
- A source can be turned off in Sources without deleting it. The app asks nothing of it, and its favorites and lists are there when you turn it on again.
- **More options** of a source: **Live TV only**, for Xtream, leaves movies and series out and spares your provider requests. **User-Agent** is the name the app gives that provider, if they ask for one.
- Sources says when each list was last updated, and when two sources are the same account.

### Changed

- When a provider fails, Nightglass waits longer after each attempt and as long as the server asks, and Sources says when it tries next. After a wrong password, a refusal or an expired subscription it waits for you to press **Refresh**.
- Lists and guides are asked of each server one at a time, whatever your subscription allows and however many sources share it. Movies and series can take longer to load. A source's live channels still come first, but may wait for a list of another source on the same server.
- Sources sign in one after another when the app starts, and nothing is asked of a server for three seconds after it refused something.
- With a subscription that allows one connection, changing channel quickly opens the last one only, and closes the one before it first. If the provider still counts the previous channel, Nightglass waits for it and tries again, or says that every connection is in use.
- Opening the app no longer downloads every list and guide again: only those older than the refresh interval, or that failed. A guide that failed is asked for alone, without the whole list.
- Logos and posters, and the details of the titles you open, are kept on the device, encrypted. They show sooner and your provider is asked for less. **Refresh** asks for the details again.
- Multi-view opens no more channels of a subscription than it allows and says so. **Retry** on the tile tries anyway.

### Fixed

- On a computer, a channel the provider refuses is tried once more instead of eight times, in multi-view too.
- A source whose address keeps answering that there is nothing there is no longer asked every ten minutes.

## [0.31.0] - 2026-12-30

### Changed

- Nightglass no longer insists when a provider refuses access or the password, as repeated refusals can get your home's connection blocked. A source that refused is not loaded again by itself, even after a restart: press **Refresh** in Sources, or edit its address.
- The same account saved at several addresses is now loaded at one address after another, not at all of them together.
- Nightglass now gives providers the same name, `Nightglass`, for lists and videos on every device. Until now, videos on a computer were asked for as `libmpv`.

### Fixed

- On Android, a refused movie or episode is asked for a second time only when another video was just closed. On every device, a live channel that drops and is then refused stops after one more attempt, and the other versions of a refused channel are left alone when they use the same account.

## [0.30.1] - 2026-12-29

### Fixed

- On Android, an Xtream account is now asked for its movies and series in two requests, as on a computer. It was asked once per category, hundreds of times for a large list, which a provider may take for abuse.
- On Android, a paused video now closes its connection when you leave Nightglass, when the screen saver starts or when you turn the TV off. It opens again where you were when you press play. Before, it could open again by itself when the TV was turned on.
- Nightglass now closes its connection to an Xtream provider within two seconds of the last request. It could stay open, unused, for up to three minutes beside the video that started next. This is meant for accounts limited to one connection.

## [0.30.0] - 2026-12-29

### Changed

- With an Xtream account limited to one connection, the catalog and guide no longer load while a video of that account plays. They wait for the video to stop, then go on. **Sources** says when they are waiting.
- With such an account, opening Nightglass no longer reloads a catalog and guide that are recent enough for the **Reload catalogs and guides** setting. **Refresh** in Sources still reloads them.

## [0.29.0] - 2026-12-28

### Changed

- On Android phones and TVs, Movies, Series and Search now cover everything your source offers, as on a computer. Posters load as you scroll. Refreshing a large source downloads more than before and takes longer.
- On Android, the **Small catalog** setting in Sources is now **Small channel list**. It only applies to live channels. Turn it off to list every channel.

### Fixed

- On Android, the next video now waits for the previous one to disconnect, and a video the provider refuses is asked for only once more. This is meant for accounts limited to one connection.
- Xtream accounts limited to one connection load their catalog, guide and series pages one request at a time, so opening a series right after launch no longer sends a burst the provider may refuse. The first load can take longer.
- When a provider refuses access, Nightglass waits an hour before refreshing that source by itself instead of asking again every ten minutes. **Refresh** in Sources still asks at once.

## [0.28.1] - 2026-12-27

### Added

- **To cast from Linux, install the Bubo helper and pair your TV first.** Choose **Cast…** in Live or the full player to send an eligible live channel to the TV.

### Changed

- Android TV opens the system keyboard first in Search and other text fields. Press Back to use the Nightglass keys. They appear automatically if the system keyboard does not open.

## [0.28.0] - 2026-12-27

### Added

- Open **Settings → Contact support** to report a problem or suggest an improvement. Open an email draft or copy the address on a computer or phone. On TV, scan the QR code with your phone.
- An iPhone and iPad build uses the touch interface and Apple's native video player for compatible streams. Swipe from the left edge to go back. Text follows the size picked in iOS. Open the privacy policy in its Settings. It is not among the downloads yet: it has to be built from the source code on a Mac.
- On a phone held sideways, the tabs move to a rail on the left and the mini player, lists and pages use the full width.
- If the small catalog hides everything a source offers, Home and Sources say so and offer the whole catalog in one press.

### Changed

- Every screen has been reviewed on computers, phones and TVs. Spacing, alignment, loading states, empty pages, button sizes and long French labels are more consistent.
- Lists and rows fade at the edge when more items follow.
- The Audio menu names formats such as AAC and Dolby Digital Plus instead of showing internal codec names.
- Search shows a program once, at its nearest showing, even when several versions of a channel carry it.
- Retrying a stream that failed says what is happening and what went wrong.

### Fixed

- On Android, the seven-day trial keeps its start date when you reopen the app. Version 0.27.0 could start a new trial each time.
- On a phone, a reminder reaches you when Nightglass is closed or behind another app. Setting the first one asks for permission to notify you. On Android 12 and later it can come up to ten minutes early.
- The Watch together card on a phone keeps a long code on one line, with Copy and Stop beside each other.
- Opening Favorites or a list from Home or My library no longer keeps an old channel filter that hid everything in it. The filter also has a button to clear it.
- A movie or channel that doesn't play says why when the cause is known: a format the device can't play, an address that no longer exists, or a refusal.
- On a phone, pressing Play before the trial or a purchase no longer turns the screen sideways behind the offer.
- Adding a source with only movies or series no longer says that no channel is ready.
- On a phone, the end of a filtered channel list no longer stays behind the keyboard.
- On a phone, the picture no longer lands too low when full screen turns it sideways.
- "Back to live" shows on small phones and in landscape too, and no longer comes and goes after a short pause.
- "Back to live" returns to where live was before the pause. It used to land a few seconds short, and further behind each time.
- The time behind live no longer counts down and jumps back in full screen on a phone.
- Posters and logos that failed to load come back once the provider answers again, without restarting the app.
- The app no longer fails to start when a source lists the same channel, movie or series twice.
- Pressing Tab in a source or channel field moves to the next field instead of its clear button, where the next letters could mute or change the channel.
- Closing the player quickly while it opens full screen no longer leaves an empty player on screen.
- Dialogs open at the top with the focus where you start, including on a phone held sideways.
- The mini player keeps its video in place after you rotate the phone.
- On a phone, tapping the mini player from Search, a schedule or Sources opens the player instead of hiding it.
- On a computer, a channel playing from another of its feeds keeps its guide, reminders and favorite in the Live view.
- If a channel refuses to open while another one plays, the one that plays keeps its controls. Retry no longer restarts it by mistake.
- On a computer, Enter and Space press the button you reached with Tab instead of opening full screen or pausing.
- A stream that stopped is no longer marked as playing, and no longer offers Pause, the seek bar, tracks, Record or Sync until you retry.
- After a channel refuses to open, changing channel up or down goes past it in both directions. On TV, Up and Down also move on from a channel that stopped.
- Retrying a movie or episode that broke off goes on from the same place instead of starting over, and Continue watching keeps that place.
- If the next episode does not open, the player says so and offers to retry it instead of staying on the episode that ended.
- **Play from the start** works for a movie or episode already in the phone's mini player.
- A series page offers the episode after the last one you watched, even if you skipped earlier ones.
- Removing a source also stops a film playing from it and a channel still opening from it. Retry, Feeds and Multi-view no longer bring its channels back.
- After you change a source's address or password, everything opens with the new one: Retry, reconnection after a lost signal, Multi-view, replays, and episodes from Continue watching. A series page of a removed source closes.
- For a source that signs in with a username and password, Continue watching no longer keeps the addresses of episodes, which contained that password. Those saved earlier are erased at the next launch.
- A damaged entry in Continue watching, for example from an edited backup, is ignored instead of stopping the app from starting.
- An episode a source lists twice appears once on its series page.
- Canceling a request to join Watch together really cancels it, even if the host accepts at the same moment, and nothing left over from a session that ended acts on the next one.
- A movie or episode that ends while the app asks about protected content no longer opens the next one over your choice.
- A channel still opening no longer starts if you lock its category meanwhile.
- Retry keeps a movie or episode in the mini player instead of opening it full screen, and works after you leave Watch together.
- On a computer and in the phone's full screen player, changing channel twice quickly moves two channels.
- **Start over** is no longer undone by a next episode still opening.
- Removing a source no longer cancels a channel from another source that is still opening.
- Multi-view no longer brings back a channel whose category was locked while it was closed.
- In Multi-view, replacing a channel stops the previous one at once. If the new one is refused, the old sound no longer goes on under the error.
- If an episode is refused, retrying it asks the source for a new list instead of using the expired address again.
- When Watch together ends, a channel that only came through the host closes instead of offering a Retry that cannot work. Starting to host no longer replaces a movie you picked just before, and neither does the host changing channel, even when your pick is slower to open than the host's.
- Choosing a protected channel, movie or episode while protected content is off cancels the one that was still opening.
- If moving playback to a nearby device needs you to sign in first, the sign-in is no longer hidden behind the Move window.
- Copying the Watch together code says so when it fails.
- Without any source of your own, you can watch and control what a host passes on to you from Live, instead of finding **No source yet** in its place.
- A channel passed on by the host plays again when the host turns sharing off and on.
- A channel passed on by the host leaves the screen a few seconds after the host stops passing it on, even if the next one is slow to open.
- Hosting from Multi-view no longer interrupts a tile while its stream is prepared for sharing, and a tile still opening is shared too.
- In a shared Multi-view, the sound stays on the tile the host listens to, even if another one is slow to open.
- **Watch alone** no longer opens a tile whose channel has gone.
- On TV, **More > Watch together** in the player shows the code and the state of the session, and lets the remote renew, resync, hide or leave it.
- In full screen, the folded Watch together label no longer stretches down the picture. Over a page it has a solid background, so the text behind it no longer shows through.
- On a phone without any source, **Join a sync** is on the first page.
- On a phone, the Watch together card sits under the picture on a channel's page, instead of covering the picture and its error. On the other pages it is at the bottom, above the mini player, and no longer covers the buttons at the top. On a short phone it stays folded until you tap it, so the channels keep their room, and the last rows of a list can be scrolled clear of it.
- When a guest cannot open the host's channel, the Watch together card says why and offers Retry, even if the channel before it still plays.
- When the host changes channel, a sign-in or a question about protected content for the previous one closes. Leaving the session or going your own way closes it too.
- A new sign-in the provider asks for in the middle of a channel no longer makes a guest stop following the host.
- On a computer, Watch together has its own row at the bottom of the window instead of a card over the page, so it no longer hides programs, search results or buttons. Folded, it is a thin line.
- On a computer, no key goes past an open window. Tab stays in Search and Esc closes it, even from a result. While Help is open, the arrows scroll it, and no key changes the page, starts a channel or ends a session behind it.
- The program selected in the guide stays in view when the window gets smaller or a session starts, unless you scrolled away from it.
- In a small window with a large interface size, Watch together folds to one line, reminders come one at a time, errors keep Retry in reach, and the guide keeps room for its channels.
- On a computer, Retry over the small picture in Live no longer sits under the hidden playback controls, and the player's text no longer shows through its channel list in a small window.
- The wheel over the full-screen player's channel list scrolls it without changing the volume or turning the sound back on. A swipe sideways over the picture leaves the sound alone too.
- Tab closes a right-click menu and goes back where it was opened, instead of moving to a button behind it. Escape closes Search or Help before the category list under them, and the arrows move through that list instead of changing the channel behind it.
- On a phone, the page moves down for a reminder, which no longer covers Back, Search or the list. Several come one at a time.
- In the guide, Page Up and Page Down take the selected program along, so the arrows and Enter no longer jump back to the earlier hour. They start from the program clicked, too.
- In the guide, Enter or a double-click on a finished program that has no replay no longer switches to its channel.
- Without a source, the first page on a computer offers **Join a sync** too.
- Watch together no longer claims to be in sync while the signal is lost, and a failed channel shows Retry once.
- In a narrow window, Sources lists every source, the guide shows the day and more of each channel name, and small Multi-view tiles keep theirs.
- File names and versions of plugins keep their dots apart.
- On TV, a selected movie or series shows its title on two lines when it is long, and search results end above the screen's edge.
- An empty favorites list other than the first one says how to add a channel to it.
- On a phone held sideways, the channel filter stays in reach and leaves room for its results under a reminder.
- A movie picked in Search while the category list is open answers the player's keys at once.
- With only the channel logos shown, Live says that your sources are loading or why the list is empty.
- Screen readers read the English interface with an English voice.
- In a narrow or low window, the page makes room for a reminder, one at a time, and an error in the player stays whole. Multi-view keeps its tiles the same size when the small ones could not hold their buttons.
- The guide no longer jumps back to the selected program when the window is resized after scrolling away.
- In Multi-view, Search is no longer under the Watch together card.
- In French, a colon, a question mark or a quotation mark no longer starts a line on its own.
- In the guide on a computer, the program you choose stays in view when its details open.
- A guest who retries their own channel gets it, even if the host changes channel meanwhile.
- A guest who joins while watching something keeps seeing why the host's channel does not play, and Next goes on from that channel, even after a lost signal and a new sign-in to their own provider.
- When a guest's signal drops just as the host changes channel or ends the session, the old channel no longer comes back over the new one or asks for a sign-in.
- The Watch together card no longer covers the menus of the TV player, the locked phone player, the channels opened over a full-screen picture or the tiles of Multi-view, where it sits in the side column.
- Asking to join a session no longer ends the one you host. On TV, **Watch together** on Home and in the side menu shows your code and lets the remote stop, leave, resync or close the session.
- On TV, the Watch together card no longer shows buttons the remote cannot reach, and a session where all is well leaves the pages clear. Its menu follows the session while it is open.
- Picking the channel you already watch keeps it, even if the host is on one you do not have.
- When the host moves from a channel only they have to one that asks you to sign in, the sign-in stays open.
- After Watch together, the next channel is the one after what you watch, not after a channel the host tried.
- A reminder waits while the phone's controls are locked or a menu is open, and appears below the buttons of a full-screen player. It no longer shows once its program is over, and the same one no longer comes twice. On TV, Up from the top of any screen reaches it, the guide included, and dismissing it returns to where you were.
- **Watch** on a reminder finds its channel in every source, not only the one shown. If the channel is gone, behind the parental PIN or protected, the app says so and what you are watching goes on. While your sources load, the reminder stays and says the channel is not available yet. In full screen, the channel opens in full screen.
- On a phone, the list of qualities and languages closes when the channel changes, instead of saving a language from the channel before.
- When a guest leaves, or the host moves on, the error of a channel that did not open, or that stopped, goes away with its Retry.
- Messages and errors over a full-screen player no longer meet a reminder or the Watch together card.
- In a Watch together session, Retry on a channel the host has left no longer opens it again and takes you out of sync, even if the host leaves it, or ends the session, while Retry is under way.
- In full screen on a phone, a channel that is slow to open is named while it loads, and the title stays the one of the picture.
- **Remind me** and **Cancel** on a program do what they say, even in the seconds after it starts.
- On a phone held sideways, reminders and Watch together no longer cover the player's buttons. Two reminders come one after the other, and the session stays folded until you open it.
- In a Watch together session, a channel you pick that does not open no longer makes you stop following the host. A message says why it did not open, while you go back to the host's channel.
- Pressing Enter in the desktop search right after typing opens the first match for what you typed, not one for the letters before.
- Showing all the results of a search keeps the programs that are on now or next at the top, and long lists go on past 400 results.
- A search left open follows the clock: when a program ends, its next airing takes its place in the results.
- On TV, closing the player returns to the item you opened, such as a search result.
- On TV, closing the channel list over a stream that stopped returns to **Retry** instead of hiding it, and a viewer who joins or leaves a session no longer takes the remote out of an open window.
- On a small phone held sideways, the first page fits the screen.
- In Multi-view, a menu or a swap closes when the host changes the grid, instead of acting on another tile.
- In Multi-view, Retry stays in view in a small tile that cannot play, under a message that scrolls.
- **Full guide** and reminders are no longer offered for a channel passed on by the host, which has no place in your guide.
- If a movie or episode ends while something you picked is still opening, the app opens your pick instead of the next episode.
- **Play from the start** is no longer undone by a channel you picked just before.
- Episodes play in order even when the source lists the last one first, and a series page resumes the same episode as Continue watching.
- On a phone, a channel is marked **Live** once it plays, not while it is still opening.
- On a phone, the channel list marks what plays, not a channel that was refused or is still opening.
- On a small phone, **Add a source** and **Show the whole catalog** can always be reached, above the mini player and the session.
- The full-screen player on a phone no longer says **Live** while it is behind the broadcast, and shows that it is reconnecting around the play button instead of behind it.
- The floating mini player on a computer says when the signal is lost or the stream stopped, and offers Retry.
- A channel, movie or episode that is slow to open says that it is loading, on every device.
- While another channel opens, the error of the one before it leaves the screen.
- Moving playback to a nearby device while it is starting asks you to wait a moment instead of saying it cannot be moved.
- Pressing Stop forgets a channel number you had started to type.
- On a computer, the controls of the full screen player no longer react to a key once they are hidden, and the seek bar works with the keyboard.
- On a phone, canceling the sign-in of a channel returns to the film you were watching.
- When a channel's backup feed asks you to sign in and you cancel, the player says why the channel stopped and offers Retry instead of loading forever.
- Double-clicking a channel that is slow to open still ends in full screen.
- Fading edges and centered dialogs display correctly on TVs and phones with an older Android System WebView.
- On TV, adding your first source keeps the focus on the form and its result, and closing a panel returns to where you were.

## [0.27.0] - 2026-12-26

### Changed

- **If you unlocked playback with a key or code in 0.26.0, you may need to enter the same key or pair again once.** Nightglass now uses a random ID for each installation instead of a system device ID. Your license still works across your devices.
- **Upgrading from before 0.26.0? Start the free seven-day trial or enter your license key to play video.** The trial includes every feature and never charges you automatically.
- The privacy policy explains how Nightglass counts trials that unlock playback, including with a gift key.

### Added

- Open **Settings → About Nightglass** to see how we check your trial and license. If uninstalling erases the app’s data, you can reinstall and start another full trial as often as you like. You may lose your sources and settings. App Store trials follow Apple’s rules.

## [0.26.0] - 2026-12-25

### Added

- **Playback now needs a trial or a license key, including after an update from an earlier version.** Try it for seven days on every device, then unlock it once for €4.99. No subscription or automatic charge. You can still browse and manage sources after the trial.
- One purchase works on your computers, phones and TVs, wherever you bought it. On a TV, approve a short code from your phone. On a computer, enter your license key.
- Lost your license key? Ask for it again on the website.
- On phones, Settings shows playback access, where you can unlock early, restore a purchase or use it on other devices.
- On Google Play for TV, play the public Lune sample without starting your trial or making a purchase.
- On Google Play for TV, restore a purchase or a redeemed code in Settings.
- Open the privacy policy in Android Settings. On TV, scan the QR code to read it on your phone.

### Changed

- Google Play TV shows the trial deadline on Home and in Settings. Restore purchase rechecks delayed purchases and redeemed codes while the dialog is open.
- Store-managed desktop builds leave app updates to the store. Direct desktop downloads keep the in-app updater.

### Fixed

- The first source added after a fresh install could be missing at the next launch. It is now kept.
- On TV, text fields have a cursor. On Android TV, go up to the text above the letters and press OK for the TV's own keyboard, with dictation if it offers it.
- On TV, holding an arrow in posters, lists, categories and seasons scrolls steadily. The highlighted item stays in view and no longer jumps to another column.
- On Android, some live channels could show their first pictures and freeze while the sound went on. The app now reads these streams correctly, and restarts the video decoder if a picture still freezes.
- A live channel that shows a few pictures and freezes no longer reopens forever: after several attempts, the channel's next feed is tried. The TV player shows when it is buffering.

## [0.24.0] - 2026-12-19

### Added

- On Android and in TV mode, press Back twice within three seconds at Home to close Nightglass. The first press shows a reminder.
- Use **Settings → Check for updates** on desktop and sideloaded Android builds at any time. Choose **Install** separately when an update is available.
- TV keyboards wrap at all four edges. Choose **Results** above the Search keyboard to reach matches.
- On TV, press OK on the **https://** or **http://** button before a server address to switch protocols. Pasting a full URL selects its protocol. Playlist fields that accept files keep both shortcuts on the keyboard.

## [0.23.0] - 2026-12-19

### Added

- On TV, choose a movie or series by title and year when online subtitles cannot identify it automatically. Use **Search by title** to try another spelling or the original title.
- Clear a provider field in one step and check a newly typed password with the eye button. On TV, use **Clear all** and **Show** on the keyboard. Saved passwords stay hidden.

### Fixed

- TV seasons show the episode count and arrows when more episodes are above or below. The highlighted episode stays in view when you hold Up or Down.
- The source editor has a visible pencil icon. Cancel and Save stay in view when the fields scroll. Export and import buttons now fit longer labels.

## [0.22.0] - 2026-12-19

### Added

- **Enter your password or MAC address again when switching servers.** Choose **Edit source** in Sources to update a server address, username, password or source name without removing the account. On a phone, open the source’s **More** menu. Favorites and playback progress stay linked to the same source. If saving fails, the previous offline catalogue stays available.
- **Keep backups private. They contain passwords in plain text.** Settings backups include working provider plugins alongside sources and credentials. Import asks before installing missing plugins and keeps installed versions.
- On TV, use **Search** in Live, Movies or Series to search just that section. Search on Home and in the side menu still covers all sections.
- On desktop, phone and TV, movie and series posters show ratings. Choose highest or lowest first, or set a minimum score. Turn on **IMDb ratings** in Settings to look up scores through Cinemeta.
- Turn on **Online subtitles** in Settings or in the TV subtitle menu to find subtitles for movies and numbered episodes. Choose a language marked **Online** to load it.
- **Quality** defaults to **Auto**. You can choose a specific quality when the stream provides multiple playable video tracks.

### Fixed

- Android can save and open settings through the system file picker. TVs without a picker offer a confirmed backup location in Nightglass’s Downloads folder.
- Desktop navigation, source forms, search, posters and playback controls now fit smaller tiled windows and larger interface scales. The guide shows two hours at a time in narrow windows. Video follows changes in display scale.
- Xtream now makes live channels playable while movies and series load. Follow the remaining progress in **Sources**.
- On TV, moving right in Sources skips disabled controls. Scrolling brings source cards and plugin rows into view.
- TV movie and episode controls show **Audio** and **Subtitles** even when a track is unavailable. Android can now use supported separate audio and subtitle files supplied by a provider.

### Security

- **Enter Xtream credentials in Add source.** Builds no longer prefill them from local environment files.
- Nightglass upgrades an existing parental PIN the next time you unlock a category. Repeated incorrect guesses trigger a short wait.
- Android grants the installer access only to the downloaded update. The app restricts scripts to its own bundled code.

## [0.21.0] - 2026-12-18

### Added

- On macOS, Nightglass explains why it needs Keychain access before macOS asks for your password. This can happen again after an update.

## [0.20.0] - 2026-12-18

### Added

- On Android, an APK installed outside a store offers new versions in **Settings**. Nightglass downloads the update and opens the system installer. The first time, allow Nightglass to install apps.
- On desktop, phone and TV, a channel whose event has not started yet, such as a match a source lists ahead of time, shows when it starts and appears dimmed until then.

### Fixed

- **If the update to this version stops at 100% on macOS or Linux, quit and reopen Nightglass once.** From this version on, installing an update restarts Nightglass on the new version instead of stopping at 100%.

## [0.19.1] - 2026-12-17

### Fixed

- On Android TV, the arrow keys on Bluetooth remotes that Android also recognizes as joysticks can move focus again.
- On TV, **Sources → Plugins** now shows a refresh icon for update checks so long labels no longer cover nearby controls.

## [0.19.0] - 2026-12-16

### Added

- On desktop, drop one or more `.wasm` plugins into Nightglass and confirm the files to install.
- On desktop, phone and TV, use **Sources → Plugins → Check for updates** for plugins that publish an update feed. You choose whether to install the new version.
- **If you use Antenne 0.4.2 or earlier, install [Antenne 0.5.0](https://github.com/MarcDownHQ/Antenne/releases/tag/v0.5.0) manually once** to enable future checks.

### Changed

- Nightglass now uses `dev.marcdown.nightglass`. Desktop moves existing app folders automatically when the new folders are absent.
- **On Android, install the matching Nightglass Migration APK over the old app first** to keep your settings, sources and plugins. Launch Nightglass Migration and wait for the ready message. Then install the regular APK and accept the transfer before adding sources or plugins. Keep the old app until you have checked the new one.

## [0.18.0] - 2026-12-15

### Changed

- On TV, phone and desktop, installing a plugin through Nightglass now adds its source automatically when no setup choices are needed. You can still add a custom stream list under **Sources**.
- With compatible plugins, start watching live TV while movies and series load in the background. **Sources** shows which service is loading, how many have finished and how many titles are available.

### Fixed

- Leaving the source setup form before it connects no longer adds the source later.
- A slow refresh can no longer overwrite a newer catalogue or restore cached data after you remove a source.

## [0.17.0] - 2026-12-14

### Added

- Move a live channel, film, episode or replay between paired devices on your local network. Confirm on the receiving screen. Nightglass waits for the original player to stop before requesting playback. The default three-second delay gives providers time to release the connection. You can adjust it per source. Desktop streams that use a separate decryption decoder cannot be sent because Nightglass cannot verify when that decoder stops.
- Home brings together upcoming programmes, available catch-up, recent additions where providers supply dates, and local desktop recordings. Remove a title from Continue watching without losing its position.

### Changed

- On TV, Home and handoff show artwork when available. Press Left during live playback to browse the schedule alongside the current picture. The list marks the playing and previous channels. Channel changes follow the list you started from. Jump back to the previous channel, or open More for handoff, Watch together and feed selection.
- On phones, Search and My library are on the bottom bar. Movies and Series are on Home. Minimize live or on-demand playback, double-tap to seek, or lock the fullscreen controls.
- On desktop, Live, fullscreen and Multi-view share channel filters and scroll positions. Return to the original live channel or watch a single tile. Press B to switch back to the previous channel.

### Fixed

- Android launchers now show the Nightglass crescent and star, including when themed icons are enabled.

## [0.16.0] - 2026-12-13

### Added

- Android phones and TVs use built-in Widevine for protected DASH and HLS streams. Sign in with your provider when prompted.
- Scan a provider’s sign-in link on TV with your phone. The original link and activation code stay on screen.
- Open the subtitle menu with the remote’s CC key when the TV passes it to Nightglass.
- Switch sources from the TV sidebar or Live. On TV and desktop, if several channels share a number, choose the channel and source when dialing it.
- Join a watch party from the TV sidebar. Enter the seven digits, then use the remote’s number keys or the on-screen keypad to find each word.
- Install a plugin from a direct link or scan a QR code to send a file from another device on the same network.
  Confirm the file on the receiving device. On TV, choose Sources → Send from phone.
- TVs without a system file picker can import plugins from the Nightglass download folder shown under From a file.

### Fixed

- Android keeps the screen awake during playback and lets the screensaver return when playback pauses or stops.
- Android can import a plugin from a document picker, including files in Downloads.
- Android now uses the system trust store for HTTPS. Connecting a source could previously hang while checking the server certificate.

## [0.15.0] - 2026-12-13

### Added

- Android phones get bottom tabs, a mini player and a channel list alongside the video in landscape or below it in portrait.
  Tap the fullscreen control to watch in landscape. Long-press a channel or episode for more options.
- Android TV gets a remote-friendly interface. Use the arrows to move, press OK to select, hold OK for more options
  and press Back to return one step. While watching live TV, press Up or Down to change channels, Left for the
  channel list, or enter a channel number. Text fields have an on-screen keyboard.
- On a computer or phone, choose Television under Settings → Interface to use a remote, arrow keys or a gamepad.
  Android TV opens directly in television mode.
- Desktop Home shows movies, series and a selection of programmes currently airing alongside the last channel.

### Changed

- All platforms use the same bundled typeface, with wider headings and aligned digits for times and channel numbers.
  Desktop menus and form controls use the same palette as the player.
- Dates and times follow the language chosen in Settings.
- Android now keeps the system icons legible against dark backgrounds and pauses playback when the app leaves the screen.
- Live and Multi-view on desktop share a channel list with category and text filters. Each remembers its own filters.
  Click the category name or press T in Live to show the categories. The arrow switches to logos only.
- Desktop volume changes more evenly across the slider. Saved playback levels stay the same.

### Fixed

- Returning from Multi-view to Live restores the previous channel and repositions the video after closing the tiles.
- The desktop player, programme details and controls fit smaller windows down to 760 × 500.

## [0.14.0] - 2026-12-12

### Added

- Plugins are added, removed and reloaded from the Sources screen, without touching the plugins folder or restarting
  the app. A file that fails to load is not added, and the sources of a changed plugin reload on their own.

## [0.13.1] - 2026-12-12

### Fixed

- Watching together, a live channel already playing when the session starts is now passed on to viewers who lack it,
  and repaired with the others, without zapping: it used to show as "Not in your sources" until it was tuned again.

## [0.13.0] - 2026-12-11

### Added

- Watch together without the channel: a viewer whose sources lack one of the host's channels can watch it through the
  host, marked "via host" and kept in sync like the others. The host turns this on in Settings (off by default); its
  live channels then play through Nightglass, which keeps their last minute to pass on while a session runs, and the
  sync card shows what it sends each viewer. Protected channels are never passed on, and the setting warns that sharing an IPTV
  subscription with people who do not have one may break the provider's terms.
- Watching together, a segment of a live channel that fails or would come too late is asked of the others watching
  the same channel, while Nightglass keeps asking its server: the first to answer fills the gap, and the picture goes
  on. Every viewer's live channels play through Nightglass while watching together, keeping their last minute for the
  others. Only viewers who get the very same stream help each other (a channel can be encoded differently from one
  subscription to another), and a protected channel, or one a plugin keeps to itself, is never sent.
- Channels served as one continuous MPEG-TS stream, with no playlist, can be watched through the host and repaired
  by the others too. Watching together, when such a channel's server stops sending, the picture goes on with what the
  others have while Nightglass opens it again.
- Watching together trusts the people you gave the code to: a segment one of them sends to fill a gap is played as it
  comes, without a check that it is the one their server sent.
- Plugins: contract 0.6.1 adds an optional `sharing` interface, for a plugin to keep a channel from being passed on.

### Changed

- **Update everyone who watches together:** Watch together speaks a new version of its protocol, so viewers and hosts
  need this version of Nightglass on both sides; an older one is told the code is not for stream sync.

## [0.12.0] - 2026-12-10

### Added

- A multi-view tile whose stream fails or drops reconnects by itself, then shows a Retry button. Following a sync, the
  card says when one of the host's tiles does not play here.

### Fixed

- Multi-view tiles no longer show their picture in the wrong place, over another tile or cut short, after joining a
  sync in multi-view or opening multi-view again.

## [0.11.0] - 2026-12-09

### Added

- Watch together in multi-view: the host shares every tile, in its order, with the 2 or 4 layout and the arrangement;
  viewers on a computer get the same multi-view, each tile kept on the host's. On Android, the player follows the tile
  the host hears.

### Changed

- Joining a sync needs nothing open first: the app finds the host's channels in its sources and plays them, from any
  screen.
- The sync card folds into a small pill once all is well, or with its hide button, and opens again when there is
  something to see.

### Fixed

- Sync and Join are now also on the Live screen, under the channel playing, not only in the full-screen player.

## [0.10.0] - 2026-12-09

### Added

- Watch together: in the player, on a live channel, Sync (`Y`) shows a two-word code; others type it in Join (`J`)
  and their player follows the host's channel, pauses and position to within a few frames. Pairing goes through the
  public magic-wormhole server, then each viewer talks to the host directly (iroh). Works on live HLS streams that
  carry program dates; only the main player is shared, not multi-view. Viewers need the same channel from the same
  kind of source; when the host's feed falls back to another, viewers follow it.

## [0.9.0] - 2026-12-08

### Added

- Linux: an AppImage, which carries mpv's library and runs on any recent distribution (glibc 2.39, as on
  Ubuntu 24.04, or later). Installed copies update themselves like the other packages.
- Linux: an Arch package (`.pkg.tar.zst`, signed with the release key), installed and updated with
  `pacman -U`.
- Every release has `SHA256SUMS`, signed with the release key (`nightglass-release-key.asc`, fingerprint
  `2EFE 9661 4E8C CABB BDD9 390F BB8B BD54 3600 48DB`), to check a download.
- Multi-view: the tiles keep their channels when you leave multi-view and come back.
- Multi-view: swap two tiles (the swap button on a tile, then the other tile), or make one the main tile in
  the Main layout; the channels play on while they move.
- Multi-view: the channel list folds away, and a volume slider sits beside the layouts.

### Changed

- Android TV: the APKs are signed with a fixed release key. **Uninstall the app once before installing this
  version**: Android refuses to update an app signed by another key, and every earlier APK had its own.
  Later versions install over this one.

### Fixed

- macOS: the app starts on a Mac without a GPU (a virtual machine), with Apple's software renderer.
- A gamepad only drives Nightglass while its window has the focus: playing a game with the pad no longer
  pauses, mutes or browses Nightglass in the background.
- Multi-view: a protected channel opens again at the right quality when its tile grows or shrinks.
- Multi-view: no bright line along the top of a tile in the Main layout's lower row.

## [0.8.0] - 2026-12-06

### Changed

- Multi-view: subtitles and sound per tile, a layout (Equal or Main, 2 or 4 tiles) that follows the window's
  shape, a Multi-view entry in the navigation rail and the V key in Live.
- Fullscreen: previous and next channel sit together after play, only for live channels.

### Fixed

- Subtitle menus stay inside the window.
- Closed captions no longer turn on by themselves; they show only when chosen, and the subtitle choice is
  remembered for the next stream.
- Icons are centred, and on Linux no longer sit too high.

## [0.7.0] - 2026-12-05

### Changed

- Plugins: contract 0.6.0, with optional interfaces, the `nightglass-plugin` crate and the WIT package.
  Plugins built for 0.5.0 still load.

## [0.6.0] - 2026-12-03

### Added

- Android TV / Google TV app.
- Linux app: `.deb` and `.rpm`.
- Provider plugins in WebAssembly, with browsers, relays, filters, programmes, tracks, chapters, storage and
  replay.
- Protected content (Widevine), off by default: Google's module is downloaded on request and runs in its own
  process.
- A Quality menu.

### Fixed

- Protected streams play the best quality the licence gives a key for, instead of a higher one that stays
  black.

## [0.5.0] - 2026-11-11

### Added

- macOS app, a universal `.dmg` for Apple silicon and Intel.
- Cinema mode in Live (T key): the categories column disappears and the preview takes the room.

Earlier Windows-only versions were tagged `windows-v*`.
