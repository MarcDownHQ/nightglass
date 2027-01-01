# Data and storage

| Data | Lifetime and location |
| --- | --- |
| Source configurations | App data, normally `sources.bin`. The entire list is encrypted and saved by writing a temporary file and renaming it. A source that is [off](../decisions/DEC-20261230-9a79f3-a-source-can-be-off-live-only-and-give-another-name.md) stays in it and keeps its caches. |
| Catalogue, guide and guide channel names | App cache, keyed by source ID and optional configuration revision. The same encryption protects cached stream URLs that can include credentials. |
| Favourites, hidden groups, progress, audio and subtitles per title, and settings | WebView local storage through `prefs`. Use stable IDs here and keep credentials out. An episode keeps its ID and labels, never its address: entries from before that rule are stripped at launch, and damaged ones ignored. An ID that is itself an address, as for an M3U channel, [is still kept](../../TODO.md#sources). |
| Title details | App cache, `details-…`: what an Xtream panel said about the titles last opened, episodes and their addresses included. Encrypted, and deleted with the source's other files. |
| Pictures | App cache, `artwork/`: logos and posters, each encrypted and named by a digest of its address. They outlive their source until newer ones [push them out](../decisions/DEC-20261230-65c94a-provider-lists-guides-details-and-pictures-are-kept.md) or 30 days pass and they are shown again. |
| Dates of lists and guides | WebView local storage, `refreshed`: when each source's list and guide last came, by source ID. Left out of exports: they date the files of this device. |
| Plugin keys | Separate space per provider ID, with optional expiry. Persistent entries go in the plugin's JSON file. Treat this storage as distinct from the encrypted source list. |
| Request journal | App data, `requests.log`: the last 3,000 requests to providers, plain text. Servers appear as a digest salted per installation, with the kind of request and its outcome, never an address, account or title. The connection report is made from it. On Android it also holds [how each video connection ended](../decisions/DEC-20270101-a93d5e-report-tells-how-each-video-connection-ended.md). |
| Provider refusals | WebView local storage, `refusals`: why each source and guide last failed and when it may be asked again, by source ID. |
| Manual JSON export | Can include plaintext passwords. Never use a real export as a test fixture. |

On Windows the app uses DPAPI. Other platforms use a data key with platform-specific storage.
The iOS build keeps its data key in Keychain under `dev.marcdown.nightglass`.
The first saves run in parallel, so one caller at a time reads or creates the key.
On Linux, if Secret Service is locked or unavailable, the app can start with an empty source list.
Check key availability before diagnosing a corrupt file. A key readiness failure leaves the source
file in place. If decryption or parsing fails after that check, the loader tries to move the file
aside with an `unreadable-…` suffix.

On macOS, the main window waits for `keychain_prepare` before mounting the app. Release builds
first try to read the current or previous key with Keychain dialogs disabled. A successful lookup
caches the key for the process. If neither entry exists, key creation waits until first use.
When access needs approval, the command returns the service name so Nightglass can explain
the request before the viewer chooses **Continue** or **Quit Nightglass**. A failed request
offers a retry. An update can require fresh approval even after the app ID migration.
Development builds use a separate key file and skip the check.

[Source edits](../features/sources.md#updating-an-account) save a random cache revision with changed
provider fields. Older sources use their ID alone. The store requests deletion of the previous files
only after the encrypted save succeeds. Even when deletion fails, the new configuration reads from
a different key.

A catalogue can reach 100 MB, so [encryption](../../windows/src-tauri/src/sources.rs) works in place instead of copying it. On Android
the last catalogue also stays in memory for [titles by page](../features/sources.md#where-movies-and-series-are-kept).
A missing or unreadable cache entry is a miss. `store.init` restores the available snapshots, then refreshes
in the background those [out of date](../decisions/DEC-20261230-65c94a-provider-lists-guides-details-and-pictures-are-kept.md). The store tracks the current catalogue and guide requests separately per
source so that a late response cannot replace a newer request's result. Check those guards when
changing source removal, reconnects or manual guide matching.

## Trials and licences

The [app](../../windows/src-tauri/src/license.rs) stores a random UUID v4 in `device-id` in its
data directory. The [licence service](../../site/worker/license.mjs) receives its domain-prefixed
SHA-256 hash in the existing device field. D1 keeps the first trial date under that hash. Deleting
only the signed copy in `access.json` leaves the date unchanged. Each Ed25519 signature binds the
reply to that installation. The app rejects tokens for an old system ID. Enter the same key or
pair again after upgrading. Existing random UUIDs in that directory still work.
Rust has no file locks on Android, so an in-process lock guards the first start there. If the lock
were an error, each launch would use a temporary ID and start a new trial.

Erasing the ID allows a fresh seven days every time. Restoring the directory can restore the ID.
On Android, the [access setup](../../windows/src-tauri/src/access.rs) puts both files under
`playback-access`, excluded from [legacy backup](../../windows/src-tauri/gen/android/app/src/main/res/xml/backup_rules.xml)
and [cloud backup and transfer](../../windows/src-tauri/gen/android/app/src/main/res/xml/data_extraction_rules.xml).
A previous local Play trial keeps its original date on upgrade. See the [installation decision](../decisions/DEC-20261226-2f4e83-installation-trials.md)
and [installation tests](../../windows/src-tauri/src/license.rs).

The page keeps programme reminders with the rest of the library. An Android phone also has a copy of the coming ones in the
`reminders` preferences, titles included, to [show them](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Reminders.kt)
while the page is away. The same rules exclude it from backups, and the page hands it over again at every start.

App Store builds use Apple's
dated zero-price trial purchase instead, measured against the service's time rather than the device clock
alone. The app also keeps the latest time it has seen and counts from it, so setting the clock back does not
extend a trial. The service's time settles a clock that is wrong either way. The app contacts the service at
launch and hourly. An outage leaves the signed copy in force. Only a confirmed full refund or a chargeback
removes access. D1 stores a SHA-256 of each licence
key, never the key. Nightglass settings exports omit the licence and the installation ID.

## Settings backups

Version 3 JSON exports take the current sources from the store, including credentials, even when
the page has no preferences. They include working provider components as Base64, up to 16 MiB each
and 32 MiB combined. The file limit is 64 MiB. Plugin storage, nearby discovery, playback handoff
state and consent to online lookups stay local. Desktop writes replace the selected file atomically.
Android uses document URIs or a confirmed file inside the app’s Downloads folder on pickerless TVs.

The native preview holds one parsed backup until the viewer confirms or cancels. Its single-use
ID ensures that only the previewed components can be installed. Import accepts earlier files and
asks separately before installing missing plugins. Existing providers and filenames take priority.
The importer stages all missing plugins before publishing them and assigns a new filename on conflict.
A failed preference write rolls back earlier writes before the source list changes. If a later settings
step fails after successful plugin installation, the app refreshes the installed providers and reports it.
If plugin collection fails during export, the viewer can approve a backup without plugins.

## Application ID migration

Desktop uses `dev.marcdown.nightglass`. A Tauri plugin runs before window creation and moves
each old `com.marcdownhq.nightglass` directory to the new name if its destination is absent.
This includes the WebView profile. A separate cache can be rebuilt if its move fails. Linux and macOS release builds look up the old key when the
new service has no entry. They save the same key under the new service and retain the original.
Windows continues to use the current user's DPAPI credentials.

Android uses separate sandboxes. The [migration APK](../../windows/README.md#moving-an-existing-android-installation)
updates the old app and snapshots portable WebView preferences on launch without starting playback. Only that build enables
the read-only provider. Each side checks the other's package and signer. With confirmation, a
fresh installation stages preferences, `sources.bin`, its data key, plugins and persistent plugin
data in private storage. An interrupted transfer can resume from a completed staging directory. A failed transfer stays on a retry screen until the copy can finish. The new app
keeps existing preferences, reloads plugins and restarts the page. Discovery consent, pairing
identity and playback handoff state stay local.

## Parental lock

The [PIN verifier](../../windows/src/lib/pin.ts) uses a fresh 16-byte salt with PBKDF2-HMAC-SHA256
and 600,000 iterations. The [library](../../windows/src/lib/library.svelte.ts) upgrades a legacy
SHA-256 verifier on a successful unlock. After five failures the wait starts at 30 seconds and
doubles up to five minutes. The attempt count and deadline survive a restart in WebView preferences.
Malformed attempt records reset the counter. Only the latest PIN change can commit, so removal
while a new PIN is being derived takes precedence. A failed derivation leaves the old PIN in place.
Anyone able to edit those preferences can remove this shared-screen lock. Source encryption is separate.

## Sources

- [Desktop migration](../../windows/src-tauri/src/migration.rs), [Android transfer](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MigrationProvider.kt),
  [staging](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/MigrationFiles.kt),
  [preference transfer](../../windows/src/lib/androidMigration.ts)
- [Main window startup](../../windows/src/main.ts), [Keychain warning](../../windows/src/lib/keychain.ts),
  [permission tests](../../windows/src/lib/keychain.test.ts)
- [Backup format and preview](../../windows/src-tauri/src/settings.rs), [plugin restore](../../windows/src-tauri/src/settings_plugins.rs),
  [Android documents](../../windows/src-tauri/src/mobile.rs), [backup tests](../../windows/src/lib/settings.test.ts)
- [Source protection and recovery](../../windows/src-tauri/src/sources.rs), [cache](../../windows/src-tauri/src/cache.rs)
- [Store](../../windows/src/lib/store.svelte.ts), [preferences](../../windows/src/lib/prefs.ts),
  [library](../../windows/src/lib/library.svelte.ts), [import and export](../../windows/src/lib/settings.ts)
- [Plugin storage](../../windows/plugin-host/src/storage.rs), [refresh tests](../../windows/src/lib/catalogRefresh.test.ts)
