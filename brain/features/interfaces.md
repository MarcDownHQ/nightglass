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

Android Settings opens the [privacy policy](../../windows/src/lib/PrivacyLink.svelte) in the selected
language. TV also shows a QR code and the address so viewers can use a phone without a TV browser.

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
The TV Back stack tries the last registered closer first. [Shared dialogs](../../windows/src/lib/Modal.svelte)
handle Escape and the TV keys GoBack and BrowserBack. The on-screen
[keyboard](../../windows/src/tv/TvKeyboard.svelte) takes precedence over the underlying dialog.
On a computer, `covered()` in [dialogs](../../windows/src/lib/dialogs.svelte.ts) keeps the keys of a page from acting under
a window or a menu: check it in every new window-level key handler. The
[desktop keys check](../../windows/scripts/check-desktop-keys.py) covers Search, Help, the category list, and a guide paged or shrunk.
The [keyboard navigation action](../../windows/src/tv/wrapKeys.ts) wraps within each row and
between top and bottom, retaining the column through wide keys. The [entry](../../windows/src/tv/TvEntry.svelte)
above the keys is a real input. On Android, opening Search or editing a field focuses it and
requests the system keyboard. The Nightglass grid appears on dismissal or after 1.8 seconds
without a keyboard. OK on the entry tries again. A vertical arrow reaching the field restores the
grid before focus moves. Search provides a Results button above the keys when matches exist.
The [Search tests](../../windows/scripts/check-tv-search.py) cover docked, floating and unavailable
keyboards, initial letter focus on computers, wrapping and moving to and from matches.
On a [provider server field](sources.md), OK switches the
protocol and Right enters the address. The keyboard shows the selected prefix before the entry.
Other URL inputs, including playlist locations, keep the HTTP and HTTPS keyboard shortcuts.
Clear all empties the active field. Only protected source inputs offer Show on the keyboard.
Closing the keyboard hides the preview. The [source controls check](../../windows/scripts/check-source-controls.py)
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

On TV, Live, Movies and Series open the letter grid with a section filter. Live includes guide
programs. Home and the side menu search the whole library. Back returns to the Search button.
In Sources the remote reveals a whole card when it fits, then individual rows for taller lists.
A remembered target must still be a focusable candidate in its group.

The page [builds for Chrome 105](../../windows/vite.config.ts) because televisions keep an old WebView. Wrap a newer CSS
feature in `@supports` and give it a fallback.

Use `t` with the English string as the key. Keep named placeholders in the French translation.
Check translated text at TV size and in phone portrait. The [design guide](../../DESIGN.md) covers
the shared style and how each interface uses it.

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
  [translation tests](../../windows/src/lib/i18n.test.ts)
