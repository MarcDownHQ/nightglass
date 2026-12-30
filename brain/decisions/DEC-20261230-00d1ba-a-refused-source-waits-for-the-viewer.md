# DEC-20261230-00d1ba A source that refused waits for the viewer

**Kind** Rule

**Status** superseded

**Who** A viewer whose home address is refused by their provider asked how to stop it for good, and turned down forcing IPv4 as a workaround for one case. They approved not asking a refused source again, loading sources one after another and not repeating a refused video. The agent chose the exceptions and delays below.

**When** 2026-12-30

**What** After a 401 or 403, or an answer that the username or password is wrong, the app never loads a source again by itself, even after a restart. The viewer does, with Refresh or by editing its address. After a 429, 458 or 509 it waits an hour. Only the status and its time are kept in preferences. Sources with the same provider and username, so one account at several addresses, load one after another, 3 seconds after a refusal. Different accounts still load together. On Android a refused video is asked for once more only within 10 seconds of closing a connection the server had accepted. A video answered 404 is not asked for again by the Android player itself. A live stream that dropped and is then refused gets one more attempt instead of seven. The app does not try the other feeds of a refused channel when they come from the same account.

**Why** Panels block a viewer's address after a run of refused requests less than about two seconds apart, and someone has to lift the block. The hour's pause was forgotten at each launch, so every old address of an account was asked again together each time the app opened. The second request for a video exists because a server may still count the connection just closed. Without one, it only adds a refusal. Panels often answer a wrong account with a 200 that says so for a list, and with a 404 for a video.

**Where** `windows/src/lib/store.svelte.ts#renew` `windows/src/lib/store.svelte.ts#refused` `windows/src/lib/store.svelte.ts#fallback` `windows/src/lib/errors.ts#refusal` `windows/src/lib/SourcesView.svelte` `windows/src/phone/PhoneSources.svelte` `windows/src/lib/fr.ts` `windows/src/lib/player.svelte.ts#dropped` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Connections.kt#justClosed`

**Tests** `windows/src/lib/catalogRefresh.test.ts` `windows/src/lib/playerRecovery.test.ts` `windows/src/lib/playPrompt.test.ts` `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/ConnectionsTest.kt`

**Evidence** The public code and guide of XC_VM, a panel of the same family, block an address after 40 refusals by default, each within 2 seconds of the one before, or after 10 different usernames or passwords in 5 minutes. Only requests whose username and password match no account count. A valid account that asks for a lot is slowed, not blocked. The viewer's TV log of 2026-12-29 shows ten sign-ins answered 403 or 404 within two seconds. Which screen or saved source sent them was not seen. From the viewer's home, a server they had not used yet answered 403 without an account, and a phone on mobile data was let in. That the app caused the block is likely, not proven. The provider's panel and limits are unknown. The app has not run on a TV with this change.

**Revisit** If a provider's own temporary 403 leaves catalogues out of date, or if blocks go on.
