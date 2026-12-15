# Data and storage

| Data | Lifetime and location |
| --- | --- |
| Source configurations | App data, normally `sources.bin`. The entire list is encrypted and saved by writing a temporary file and renaming it. |
| Catalogue, guide and guide channel names | App cache, keyed by source ID. The same encryption protects cached stream URLs that can include credentials. |
| Favourites, hidden groups, progress and settings | WebView local storage through `prefs`. Use stable IDs here and keep credentials out. |
| Plugin keys | Separate space per provider ID, with optional expiry. Persistent entries go in the plugin's JSON file. Treat this storage as distinct from the encrypted source list. |
| Manual JSON export | Can include plaintext passwords. Never use a real export as a test fixture. |

On Windows the app uses DPAPI. Other platforms use a data key with platform-specific storage.
The iOS build keeps its data key in Keychain under `dev.marcdown.nightglass`.
On Linux, if Secret Service is locked or unavailable, the app can start with an empty source list.
Check key availability before diagnosing a corrupt file. A key readiness failure leaves the source
file in place. If decryption or parsing fails after that check, the loader tries to move the file
aside with an `unreadable-…` suffix.

A missing or unreadable cache entry is a miss. `store.init` restores the available snapshots, then starts
refreshes in the background. The store tracks the current catalogue and guide requests separately per
source so that a late response cannot replace a newer request's result. Check those guards when
changing source removal, reconnects or manual guide matching.

## Sources

- [Source protection and recovery](../../windows/src-tauri/src/sources.rs), [cache](../../windows/src-tauri/src/cache.rs)
- [Store](../../windows/src/lib/store.svelte.ts), [preferences](../../windows/src/lib/prefs.ts),
  [library](../../windows/src/lib/library.svelte.ts), [import and export](../../windows/src/lib/settings.ts)
- [Plugin storage](../../windows/plugin-host/src/storage.rs), [refresh tests](../../windows/src/lib/catalogRefresh.test.ts)
