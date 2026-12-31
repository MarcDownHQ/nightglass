# Distribution

| Change | Trigger | Result |
| --- | --- | --- |
| App | `vX.Y.Z` | One GitHub draft for all platforms. Publishing makes the update and downloads visible. |
| Plugin contract | `contract-vX.Y.Z` | WIT package on GHCR. Rust plugins depend on the git tag. |
| Website | Non-Markdown site changes or a Site workflow change on `master` | Static site deployed with Wrangler. |

## App

The production WebView runs bundled scripts and connects to native IPC. Its connection policy also allows HTTPS
on Stremio subdomains for the separately opted-in ratings and subtitle services. The client
uses fixed metadata and discovery hosts, checks download hosts and paths, and rejects redirects.
Provider images may use
HTTP or HTTPS and come through the app's own `artwork:` scheme. Vite only exposes environment variables prefixed with NIGHTGLASS_PUBLIC_ in addition
to its built-ins. Enter provider credentials through the source form. The Android FileProvider shares
only the updates directory and the native installer accepts the two expected APK names.

`scripts/release.sh bump` dates the English Unreleased section and updates the Tauri, Cargo and
npm versions and lockfiles. Review the diff on a release branch. The Release workflow runs the
[app checks](testing.md#ci-builds-and-caches) on PRs and pushes to `master`. A packaging PR or
manual run can assemble a signed preview from the same platform artifacts. Only an app tag creates
the draft. After merge, `scripts/release.sh tag` requires a clean `master` level
with `origin/master` and checks the version and notes before pushing the tag.

The four platform jobs feed one assembly step. One `latest.json` contains the Windows installer,
both Mac architectures pointing to the universal archive, and the Linux deb, rpm and AppImage
update entries. The Mac disk image, Arch package and Android APKs are separate downloads.
Each ARM target produces a regular APK and a [migration APK](storage.md#application-id-migration)
signed with the same key. The helper uses the `-migration.apk` suffix so the site selects the regular
package by its architecture suffix. The updater uses Tauri signatures. The Windows installer restarts
Nightglass itself. On macOS and Linux the page calls `relaunch` once the new version is in place.
The release key signs the checksum list and the Arch package.

The desktop bundles include [Rust notices](../../windows/licenses/rust-crates.html).
The Release workflow regenerates them with cargo-about 0.9.3 and the locked dependency graph
for Windows, macOS and Linux. A missing or changed report fails the frontend job before publication.
The generator adds upstream credits from the locked AWS-LC, curve25519-dalek and sha1_smol crates.
The template omits the app’s own version so a release bump alone leaves the notices unchanged.

For a desktop store build, pass `--features store-managed` to Tauri. The
[native startup](../../windows/src-tauri/src/lib.rs) skips registration of the app updater.
On macOS a receipt in the main bundle also disables it. The [page](../../windows/src/lib/updater.svelte.ts)
reads this decision before mount and hides app update controls on store builds or detection failure.
Run `cargo test -p nightglass --features store-managed --lib store_build_skips_the_updater_without_a_receipt`
from `windows/` to test the receipt-free build. This leaves plugin management independent.

Direct release builds check at launch. Settings can repeat the check even after a current version or
a network error. Checks and installs are mutually exclusive. Only Install starts a download.
The [updater tests](../../windows/src/lib/updater.test.ts) exercise retries and overlapping requests.

Android has no Tauri updater. A copy installed outside a store (no installer, `adb`, a system package
installer or Nightglass itself) reads the same `latest.json` version, downloads the release's
`nightglass-<abi>.apk` into the updates subdirectory of its cache and opens the system installer through the `FileProvider`.
Android accepts it only with the installed app's signature. Store installs and the migration app never
check. The native check returns null for an unsupported installation and an empty offer for a
current APK. Only startup clears old downloads so a manual check leaves an installer in progress
alone. The first install asks the viewer to allow Nightglass to install apps.

The [release skill](../../.claude/skills/release/SKILL.md) covers verification and publication.
The [site](../../site/README.md) reads the latest published release from GitHub at page load.
The [Android row](../../site/src/components/Get.astro) also links to Google Play for TV. Its badge
works without JavaScript and stays separate from the [GitHub download links](../../site/src/scripts/downloads.ts)
because Play reviews releases independently. See the [site checks](../../site/README.md#app-releases).
A normal app release needs no site deployment.

## iOS

The [local iOS build](../../windows/README.md#ios) is separate from the GitHub release.
The [build script](../../windows/scripts/ios.sh) generates the Xcode project, archives for arm64
and [exports](../../windows/scripts/ios-export.sh) a distribution IPA for `dev.marcdown.nightglass`.
Export uses the team's App Store profile and leaves the file on the build Mac.

## Paid builds

Every published build has the seven-day trial and the €4.99 unlock. Direct builds use the
[licence service](../../site/README.md#licence-service). Set `NIGHTGLASS_PAYWALL=off` to
[build](../../windows/src-tauri/build.rs) without a trial, offer or licence check. The build refuses it on a
tag and for the Mac App Store. Debug builds and `NIGHTGLASS_LICENSE=sandbox` use the sandbox service, which a
tag also refuses. One purchase unlocks every platform through its licence key.

[mac-store.sh](../../windows/scripts/mac-store.sh) builds a sandboxed app with the updater off.
Configure two non-consumables in App Store Connect. Set `dev.marcdown.nightglass.mac.trial`
to zero and name it “7-day Trial”. Set `dev.marcdown.nightglass.mac.playback` to a €4.99
base price. StoreKit supplies the displayed price and original trial date. See
[Apple’s trial rules](https://developer.apple.com/app-store/review/guidelines/#in-app-purchase).
This is a test build. Submission still needs store provisioning, replacement of the
private WebKit transparency path, validation of the sandboxed media helper and live product setup.
[Native checks](../../windows/scripts/check-apple-access.sh) run for both channels without a purchase.

## License reporting

Use the [local dashboard](../../site/README.md#local-license-dashboard) for live licenses and gifts.
The [server](../../site/admin/server.mjs) listens on loopback. Its per-launch token travels in the
URL fragment. Only a same-origin request with the token can load a report or create or retrieve
a gift. The [report](../../site/admin/data.mjs) pages through D1 and Paddle, omits store receipts and
groups earnings by transaction currency. Refunds can precede the next license check. Revoked share
is the fraction of all issued keys currently revoked. Lifetime keys have no subscription churn.

[Trial unlocks](../../site/worker/migrations/0002_trial_unlock.sql) count installations. A clean reinstall can count again.
Version 0.26.0 counted devices when a system identifier was available. The
[Worker](../../site/worker/license.mjs) marks a trial when it returns a key activation or redeemed
pairing, including gifts. The flag survives later revocation. A late unlock moves the trial from
expired to unlocked. The dashboard divides expired trials without a recorded unlock by all expired
without unlock plus unlocked trials. Running trials and unknown outcomes from before the migration
are excluded. Missing activation reports and store purchases made without a key limit this measure.
The service stores no link from a trial to an order.

## Google Play

The [Android script](../../windows/scripts/android.sh) builds a signed Android TV bundle separately
from the GitHub APKs. The [release overlay](../../windows/src-tauri/gen/android/app/src/play/AndroidManifest.xml)
requires Leanback and removes the package installation permission. The native bridge refuses APK
updates even when the installer is unknown. Run the [bundle checks](../../windows/scripts/check-play.py)
before uploading. The [review playlist](../../site/public/review.m3u) and both privacy pages ship with the website.

The Play build uses the app version code plus four. It includes [Play Billing](../../windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/PlayAccess.kt).
The [direct APK](../../windows/src-tauri/gen/android/app/src/direct/java/dev/marcdown/nightglass/Distribution.kt)
omits the billing dependency. The Play build queues a
[background acknowledgement](../../windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/AcknowledgeUnlock.kt)
per verified token. Android WorkManager keeps this work across restarts and retries transient failures.
If Play reports `ITEM_NOT_OWNED`, the worker checks current purchases again. It retries on a failed
query or when the token still needs acknowledgement. The [release rules](../../windows/src-tauri/gen/android/app/proguard-rules.pro)
preserve the WorkManager database and worker constructors. Launch the optimized bundle on TV to check startup.
Play may reconnect on a worker thread. Deliver its callbacks on the main thread and ignore them after
the store closes. With Play signed out, start the trial and wait for a reconnect. Check the trial expiry in
Settings and check the log for WebView thread errors.
A buyer can choose **Settings → Playback access → Use on other devices** on the
[TV](../../windows/src/tv/TvUnlock.svelte). The [licence service](../../site/worker/license.mjs)
checks the token with [Google Play](../../site/worker/providers.mjs) and returns the same key
on repeat claims. See [account setup](../../site/README.md#google-play-purchases) and
[claim and refund tests](../../site/worker/license.test.mjs).

Before sending a release for review:

1. Set up the merchant account and upload the signed TV bundle. Keep the download free. Create
   `nightglass_tv_unlock` as a one-time product with one permanent buy option. Set the base price
   to €4.99, review localized prices and activate it where Play supports sales. Check availability
   against distribution countries. The app displays Google's price and never consumes the purchase.
2. Disclose the seven-day playback limit and one-time unlock in both listings and reviewer instructions.
   Close the offer without starting a trial. Import the [review playlist](../../site/public/review.m3u)
   and play Lune. Keep the [Acadia clip](../../site/README.md#demo-channels) at the URL that
   [the player](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt) recognises.
   Verify a different stream still requires access.
   Review the privacy policy. Declare the hashed installation identifier and purchase token in Data safety. Only the trial starts when the viewer selects it.
3. Run `./gradlew -PnightglassPlay=true :app:testUniversalDebugUnitTest` in
   `windows/src-tauri/gen/android` after Tauri generates the Android files. On a TV with a
   [license tester](https://developer.android.com/google/play/billing/test), verify purchase, decline,
   cancellation, pending approval, acknowledgement, restore on a second install and revocation.
   [Generate single-use promo codes](https://support.google.com/googleplay/android-developer/answer/6321495)
   for gifts and verify redemption outside the app. Never add a hidden PIN or test account override.

## Contract

The contract workflow checks that the tag, crate and WIT package versions agree. Review
[compatibility](plugins.md) before publishing. The registry configuration lives in
`contract/registries.toml`, and the crate comes from this repository at the contract tag.

## Sources

- [Dashboard tests](../../site/admin/admin.test.mjs), [trial and gift tests](../../site/worker/license.test.mjs)

- [Version script](../../scripts/release.sh), [assembly](../../.github/workflows/release.yml),
  [updater](../../windows/src/lib/updater.svelte.ts), [APK updater](../../windows/src-tauri/src/apk_update.rs), [public key](../../nightglass-release-key.asc)
- [Windows](../../.github/workflows/windows.yml), [macOS](../../.github/workflows/macos.yml),
  [Linux](../../.github/workflows/linux.yml), [Android](../../.github/workflows/android.yml)
- [Contract](../../.github/workflows/contract.yml), [registry](../../contract/registries.toml),
  [site](../../.github/workflows/site.yml), [download table](../../site/src/scripts/downloads.ts)
