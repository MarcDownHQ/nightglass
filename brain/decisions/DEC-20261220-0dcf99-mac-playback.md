# DEC-20261220-0dcf99 Mac playback purchases

**Kind** ADR

**Status** superseded

**Who** The maintainer requested both Mac channels, the seven-day trial and €4.99 permanent unlock and identified Paddle as the existing merchant setup. The agent chose separate billing integrations, opt-in builds, Resend delivery and offline access after validation.

**When** 2026-12-20

**What** StoreKit handles two non-consumables, the zero-priced trial and paid unlock. Only the direct download starts a local trial and accepts an emailed Paddle order key. Each channel enforces seven elapsed days in native playback. No automatic charge. Default builds and checkout remain unchanged until configured.

**Why** Mac App Store customers restore with their Apple Account. Direct customers can use a key without signing up for a Nightglass account. An outage must not remove a validated purchase.

**Where** `.github/workflows/macos.yml` `.github/workflows/site.yml` `brain/impact.json` `site/src/components/Privacy.astro` `site/worker/mac.mjs` `site/wrangler.jsonc` `site/wrangler.sandbox.jsonc` `windows/scripts/mac-store.sh` `windows/src-tauri/Cargo.toml` `windows/src-tauri/Entitlements.store.plist` `windows/src-tauri/build.rs` `windows/src-tauri/mac/Access.swift` `windows/src-tauri/src/lib.rs` `windows/src-tauri/src/mac_access.rs` `windows/src-tauri/src/mpv.rs` `windows/src-tauri/tauri.mac-store.conf.json` `windows/src/App.svelte` `windows/src/lib/MacUnlock.svelte` `windows/src/lib/SettingsDialog.svelte` `windows/src/lib/TitleBar.svelte` `windows/src/lib/fr.ts` `windows/src/lib/macAccess.svelte.ts` `windows/src/tv/TvSettings.svelte` `windows/src/tv/TvShell.svelte`

**Tests** `windows/scripts/check-exit-updates.py` `windows/scripts/check-mac-offer.py` `site/worker/mac.test.mjs` `windows/scripts/check-mac-access.sh` `windows/src-tauri/mac/AccessTests.swift` `windows/src/lib/macAccess.test.ts`

**Evidence** The maintainer’s Mac request and Paddle clarification on 2026-12-20. [Apple review guidelines](https://developer.apple.com/app-store/review/guidelines/#in-app-purchase) and [Paddle transactions](https://developer.paddle.com/api-reference/transactions/get-transaction).

**Revisit** Before launch, validate the sandbox and store packaging, reconciliation process and refund handling.

**Alternatives** Direct-only sales would avoid separate Apple settlement but remove the requested storefront. A shared account would require an entitlement service.

**Consequences** Storefront purchases are independent. The direct checkout uses a separate signing secret, needs email delivery and checks refunds on launch. Publishing requires separate approval.
