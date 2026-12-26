# DEC-20261226-f7dc13 Support contact

**Kind** Rule

**Status** active

**Who** The maintainer asked for an in-app reporting channel for paying viewers without promising immediate fixes. The agent chose private email to the existing support inbox and made it available to everyone.

**When** 2026-12-26

**What** Put Contact support next to About in every Settings screen. Offer a draft and address copying on computers and phones. Show a locally generated QR code on TV. Keep the address visible even when those actions fail. Desktop launchers cannot confirm a draft opened, so show the copy fallback on handoff. Handle GoBack and BrowserBack like Escape for the top shared dialog on TV. Prefill only the recipient and Nightglass version in the subject. Ask for the device and steps and warn against sharing credentials. Keep plugin links restricted to the existing web schemes.

**Why** A viewer with a failed activation must still be able to ask for help. Private drafts let people review their message before sending, keep credentials out of public issues and work without a GitHub account. A phone can compose the message for a TV.

**Where** `brain/impact.json` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt` `windows/src-tauri/ios/Sources/Player.swift` `windows/src-tauri/src/lib.rs#SUPPORT_DRAFT` `windows/src-tauri/src/mobile.rs` `windows/src/App.svelte` `windows/src/lib/About.svelte` `windows/src/lib/Modal.svelte` `windows/src/lib/SettingsDialog.svelte` `windows/src/lib/Support.svelte` `windows/src/lib/dialogs.svelte.ts` `windows/src/lib/fr.ts` `windows/src/phone/PhoneSettings.svelte` `windows/src/tv/TvSettings.svelte`

**Tests** `windows/src-tauri/src/lib.rs#support_draft_contains_only_the_inbox_and_app_version` `windows/scripts/check-offer.py#check_support`

**Evidence** Maintainer request on 2026-12-26. The website already lists the inbox in [its footer](../../site/src/components/Foot.astro).

**Revisit** If the support address changes, update the draft, mobile validation, displayed address and website together. Reconsider a ticket system if email stops meeting support needs.
