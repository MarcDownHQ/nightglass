# Desktop, phone and TV

The selected interface and the native platform are separate choices. A computer in TV mode still
plays with libmpv. An Android phone in TV mode still uses Media3. `device.init` asks Android about the device
and screen insets before first paint, then validates the saved preference. `App.svelte` imports only
the selected shell. The store, player, language and common dialogs survive a shell switch.

| Device | Available interfaces | Input to check |
| --- | --- | --- |
| Computer | Desktop, TV | Mouse, keyboard and gamepad |
| iPhone and iPad | Phone | Touch, rotation and safe areas |
| Android phone | Phone, TV | Touch, long press, rotation, system Back |
| Android TV | TV | Direction pad, OK, held OK, Back and number keys |

On Linux, the desktop live preview and full player share a [Cast picker](../../windows/src/lib/CastDialog.svelte).
Select a paired Bubo TV or press Escape to cancel startup. **Stop casting** appears once the
helper signals readiness. Leaving the desktop shell closes the session. See [playback](playback.md#casting-a-live-channel-to-bubo).

**Settings → [Contact support](../../windows/src/lib/Support.svelte)** works regardless of playback
access. The [native commands](../../windows/src-tauri/src/lib.rs) open an email draft or render
the same link as a QR code locally. The recipient and versioned subject are fixed. The app supplies
no message body, attachments or identifiers. Desktop and phone users can also copy the address.
Desktop launchers can exit without opening a draft, so the dialog points to the copy button
after handing off to the system.
On TV, the address stays visible if QR generation fails. [Interface tests](../../windows/scripts/check-offer.py)
cover focus, scrolling, copying and missing mail apps. The [native tests](../../windows/src-tauri/src/lib.rs)
check the draft and keep plugin QR links restricted to web addresses.

**Settings → [About Nightglass](../../windows/src/lib/About.svelte)** explains installation IDs,
full repeat trials after clean installs, possible data loss and the App Store exception. Owners
see a thank-you. The [interface checks](../../windows/scripts/check-offer.py) open it in English
and French on desktop, phone and TV and verify focus returns after closing.

Android Settings opens the [privacy policy](../../windows/src/lib/PrivacyLink.svelte) in French
for a French interface and English otherwise. The checkout link uses the same mapping. TV also shows a QR code and the address so viewers can use a phone without a TV browser.

The [TV unlock dialog](../../windows/src/tv/TvUnlock.svelte) appears only when the Android
build identifies itself as the Play distribution. Back dismisses it without starting a trial.
Only **Start 7-day trial** starts the clock. Home and Settings → Playback access show the local end
date and time during the trial. Expiry leaves browsing and source management available. The TV
shows the local price when Play supplies it. There is no automatic charge.

The Play dialog offers **Already unlocked on another device?**. It shows a short code to approve on the
[activation page](../../site/src/pages/activate.astro), and **Use on other devices** shows the key of a Play
purchase. It never mentions another way to pay.

After **Restore purchase**, keep the dialog open to retry an empty result for about ten minutes.
Use the same Google account that bought the unlock or redeemed the code. **Open Play checkout**
is a separate action that can refresh stale ownership. If Play asks for payment after a purchase
or code redemption, back out without confirming another charge. Back stops the automatic checks.
The remote keeps focus in the dialog while a player error arrives. The [prompt tests](../../windows/src/tv/access.test.ts)
cover purchases, expiry and updates after dismissal.

Only computers use the Gamepad API, including in TV mode. Android handles D-pad presses as
key events. Activating the Gamepad API in Android WebView can intercept arrows from Bluetooth
remotes that Android also identifies as joysticks. Test with the physical remote because injected
arrow keys can still work when the remote fails.

The phone shell keeps tabs underneath detail pages. Check returning from a movie or episode page,
the mini player and landscape full screen. In [landscape](../../windows/src/phone/PhoneShell.svelte) the
tabs form a rail on the left and title pages shorten their banner, so Play stays above the mini player.
Scrolling lists use [`fades`](../../windows/src/lib/fades.ts) at the edge they continue past. It mirrors the scroll
position into a mask, and drops the mask while a dialog is open inside the list because a mask also
clips fixed children. [Dialogs](../../windows/src/lib/Modal.svelte) pick their first useful control and open at the
top, which the [dialog tests](../../windows/src/lib/dialogs.test.ts) cover. On TV, use focusable controls. The top visible layer owns
focus, and `data-focus-group` remembers the last control inside a row or column. Set a sensible
`data-focus-default` for a new panel. Check that arrows can also leave it. Held OK opens a menu.
The TV Back stack tries the last registered closer first. Over the bare picture, Back stops what plays, live TV
included, and the focus returns to that channel in the Live list. The [TV Back check](../../windows/scripts/check-tv-back.py)
covers it and the Stop button. [Shared dialogs](../../windows/src/lib/Modal.svelte)
handle Escape and the TV keys GoBack and BrowserBack.
On a computer, `covered()` in [dialogs](../../windows/src/lib/dialogs.svelte.ts) keeps the keys of a page from acting under
a window or a menu: check it in every new window-level key handler. The
[desktop keys check](../../windows/scripts/check-desktop-keys.py) covers Search, Help, the category list, and a guide paged or shrunk.
On Android TV, [`edit`](../../windows/src/tv/focus.ts) opens the system keyboard for every text field.
Gboard shows its row of digits for passwords only, so the field is made one for an instant and
back. A focused field is read-only until OK, except in [Search](../../windows/src/tv/TvSearch.svelte),
which opens the keyboard at once. It then stays editable while the keyboard is hidden or another
window is in front, so late text still arrives. Done only closes the keyboard. Search moves to the
first result. The [shell](../../windows/src/tv/TvShell.svelte) moves the page up when a floating
keyboard would cover the field. The [Search tests](../../windows/scripts/check-tv-search.py) cover a
word still being composed, a hidden keyboard, a window in front and TV mode on a computer.
On a [provider server field](sources.md), OK switches the
protocol and Right enters the address. Show and Clear are at the right of a filled source field.
The [source controls check](../../windows/scripts/check-source-controls.py)
exercises the remote keys, phone and desktop fields and the bundled pencil icon.

At Home on Android or in TV mode, [Back](../../windows/src/lib/device.svelte.ts) shows a
three-second confirmation pill. A second press finishes the Android task or closes the TV window.
Other navigation or a loss of focus cancels the prompt. See the [timer tests](../../windows/src/lib/device.test.ts)
and the [built UI check](../../windows/scripts/check-exit-updates.py), which also exercises manual
[update checks](../architecture/distribution.md) in Settings across the three interfaces.

The [TV series page](../../windows/src/tv/TvSeriesPage.svelte) shows the episode count for the selected
season. Chevrons indicate more rows above or below. Episode rows use immediate scrolling, including
when focus returns to a remembered row. Held arrows advance at most once every 110 ms.
That pace applies to [every TV screen](../../windows/src/tv/focus.ts). Presses that follow fast scroll at once,
and a category or season passed on the way opens only if the focus rests on it. The
[held arrow check](../../windows/scripts/check-tv-scroll.py) covers walls, categories and seasons.
Run the [episode navigation check](../../windows/scripts/check-tv-episodes.py) after building the app.

Desktop adapts to the available space in CSS pixels after zoom. At 900 px wide or less,
a movie opens a full detail page. At 640 px or less the category button opens a searchable
list. In narrow windows Multi-view puts the channel picker in a drawer.
Less than 680 px wide or 420 px high, one reminder at a time takes a row of its own above the page.
On a phone it always does: `ReminderBanner` sets `--reminder-room` and `PhoneShell` moves down by it. The
[phone reminder check](../../windows/scripts/check-phone-reminder.py) taps the buttons under it.
It also opens the player from the mini player over another page.
Phones [leave reminders with the system](../decisions/DEC-20261227-59a16b-system-keeps-phone-reminders.md),
which shows them while the app is closed or behind another one.

iOS tells the page what Android tells it through its insets. [`Surroundings.swift`](../../windows/src-tauri/ios/Sources/Surroundings.swift)
calls `__ngKeyboard`, `__ngBack` for a swipe from the left edge, and `__ngTextScale` for the text size picked in
iOS, up to 135%. It also keeps WebKit from sliding the page when a field takes the focus.
On both phones the keyboard covers the tabs and the mini player first, and the screen or page above ends where it starts.
[`device.svelte.ts`](../../windows/src/lib/device.svelte.ts) applies them.
Check a tall narrow window (380 by 450) as well as the smallest one.
The next channel goes to the tile clicked, else to the first empty one, else to the one heard. The picker names that
tile, and the [tile tests](../../windows/src/lib/tilesState.test.ts) cover the order. For playback, check
both window resizing and a change of pixel ratio with the same logical dimensions. The
[video surface](../../windows/src/lib/video.svelte.ts) uses physical pixels for native placement.

On TV, Live, Movies and Series open Search with a section filter. Live includes guide
programs. Home and the side menu search the whole library. Back returns to the Search button.
In Sources the remote reveals a whole card when it fits, then individual rows for taller lists.
A remembered target must still be a focusable candidate in its group.

TV Live is a list or, with `options.liveTiles`, [rows of tiles](../../windows/src/tv/TvLiveRows.svelte). Movies and Series are a
grid or, with `options.titleRows`, [rows of posters](../../windows/src/tv/TvTitleRows.svelte). Both use [TvRows](../../windows/src/tv/TvRows.svelte)
under the same [stage](../../windows/src/tv/TvStage.svelte) as Home. `LiveTabs.rows` and
[`TitleRows`](../../windows/src/lib/titleRows.svelte.ts) give the rows. The second also gives [TV Home](../../windows/src/tv/TvHome.svelte) its rows of movies and series, sorted by the backend. Each one draws all its cards, so it stops at 20 and **See all** opens
the wall of [TvLive](../../windows/src/tv/TvLive.svelte) or the grid of [TvBrowse](../../windows/src/tv/TvBrowse.svelte). The scroll
padding relies on the fixed height of a row's title and cards: change them together. A poster whose title has not come yet
keeps its place, because the focus can be on it. The [TV Live check](../../windows/scripts/check-tv-live.py) and the
[title rows check](../../windows/scripts/check-tv-title-rows.py) cover the remote. The [Home check](../../windows/scripts/check-tv-home.py) presses Down from every row.

The page [builds for Chrome 105](../../windows/vite.config.ts) because televisions keep an old WebView. Wrap a newer CSS
feature in `@supports` and give it a fallback.

## Languages

[All three settings screens](../../windows/src/lib/i18n.svelte.ts) share English, French
and Thai. Automatic mode follows the device language, including changes while the app runs.
A manual choice survives restart. Dates and numbers keep device conventions when the language
matches. The device controls text input independently. [TV search](../../windows/scripts/check-tv-search.py)
checks Thai composition and focus after pressing Enter.

English messages are the keys and fallback for `t`. Keep named placeholders in every dictionary.
`plural` uses Intl categories. Counts use locale formatting and channel identifiers remain strings.
The [layout test](../../windows/scripts/check-languages.py) checks Thai and expanded labels in
desktop, phone portrait and TV settings. It compares clamped Thai titles with the font’s
natural line height on each home screen. It also checks the next programme on TV, the
phone schedule tab in landscape, fullscreen controls at 320 pixels and the standalone
[plugin upload page](../../windows/src-tauri/src/send-plugin.html), which uses the phone browser language.
See the [language decision](../decisions/DEC-20261231-484bd4-app-languages.md),
[layout decision](../decisions/DEC-20261231-398d32-localized-layout.md) and [design guide](../../DESIGN.md).

## Offer outside Google Play

[Unlock](../../windows/src/lib/Unlock.svelte) is shared by computers, phones and televisions. The title bar
and Settings show the current trial state. The [state model](../../windows/src/lib/access.svelte.ts)
opens the direct offer at launch. App Store customers open it from the interface or by attempting playback.
Computers and phones take a typed license key. [Phone settings](../../windows/src/phone/PhoneSettings.svelte) open the offer at any time. A television shows a QR code to pay and a
[short code](../../windows/src/lib/LicenseLink.svelte) to approve from a phone. The focus starts on the button
that starts the trial or unlocks playback, and returns there after a code is cancelled.
[State tests](../../windows/src/lib/access.test.ts) cover transitions and duplicate actions. The
[offer check](../../windows/scripts/check-offer.py) covers focus in English and French.

## Sources

- [Live preview](../../windows/src/lib/LiveDetails.svelte), [full player](../../windows/src/lib/PlayerScreen.svelte),
  [Cast picker](../../windows/src/lib/CastDialog.svelte), [Cast tests](../../windows/src/lib/cast.svelte.test.ts)
- [TV search](../../windows/src/tv/TvSearch.svelte), [search index](../../windows/src/lib/searcher.svelte.ts),
  [sources](../../windows/src/lib/SourcesView.svelte), [plugins](../../windows/src/lib/Plugins.svelte)
- [Device selection](../../windows/src/lib/device.svelte.ts), [shell loader](../../windows/src/App.svelte),
  [desktop](../../windows/src/lib/DesktopShell.svelte), [gamepad](../../windows/src/lib/gamepad.ts)
- [Phone shell](../../windows/src/phone/PhoneShell.svelte), [phone state](../../windows/src/phone/state.svelte.ts)
- [TV shell](../../windows/src/tv/TvShell.svelte), [focus](../../windows/src/tv/focus.ts), [Back](../../windows/src/tv/back.ts)
- [Translation](../../windows/src/lib/i18n.svelte.ts), [French](../../windows/src/lib/fr.ts),
  [Thai](../../windows/src/lib/th.ts), [translation tests](../../windows/src/lib/i18n.test.ts)
