# Nightglass website

[The product site](https://nightglass.marcdown.dev) serves English at `/` and French at `/fr/`.
Astro generates static pages without a server adapter or client framework.

```sh
cd site
npm ci
npm run dev       # http://localhost:4321
npm run build     # Check types and write dist/
```

The Android privacy policy lives at `/privacy/` and `/fr/privacy/`. The site footer and Android
Settings link to these routes. The two pages share [Privacy.astro](src/components/Privacy.astro)
and work without JavaScript.

The terms (`/terms/`, `/fr/terms/`) and the refund policy (`/refunds/`, `/fr/refunds/`) come from
[Legal.astro](src/components/Legal.astro). The footer and `/buy` link to them. Paddle checks these pages and
their price against the live catalogue, so change them together.

## Deployment

The [Site workflow](../.github/workflows/site.yml) checks and builds PRs that change `site/` or
the workflow itself. Markdown-only edits skip the build and deployment. On `master` the workflow
deploys after a successful build. To redeploy, run the workflow manually on `master`.

Only the deployment step receives the repository's `CLOUDFLARE_API_TOKEN` secret.
[wrangler.jsonc](wrangler.jsonc) configures the Cloudflare account and the domain serving `dist/`.

To deploy locally from `site/`, sign in with `npx wrangler login` and run the following command.

```sh
npm run build && npx wrangler deploy
```

## App releases

On page load, the browser queries GitHub for the [latest published release](https://api.github.com/repos/MarcDownHQ/nightglass/releases/latest).
The date, direct download links, sizes and checksums all come from that release. If JavaScript is disabled
or GitHub is unavailable, the table links to the permanent latest-release page. A new app release
requires no website edit or deployment.

The [Android row](src/components/Get.astro) links to [Google Play](https://play.google.com/store/apps/details?id=dev.marcdown.nightglass)
for Android TV and Google TV even when GitHub is unavailable. The APKs also support phones.
Google reviews Play updates separately. The [English](public/badges/google-play-en.png) and
[French](public/badges/google-play-fr.png) badges use Google's localized artwork with transparent
padding trimmed. Check both locales with JavaScript disabled, then switch languages with a release
loaded and verify that the store link and both ARM APKs remain available.

Both languages use the same Astro components. Switching languages replaces only the fragments
and attributes marked `data-i18n`. Players, reminders and the current session stay active.

## Layout

```text
src/copy.ts              English and French copy with matching types
src/scripts/downloads.ts GitHub release version and assets
src/pages/               index.astro and fr/index.astro
src/components/          One file per section, assembled by Page.astro
src/styles/global.css    Night theme tokens from DESIGN.md and styles by section
src/tv/                  Channel schedules, scenes, screens and player
src/scripts/             Live TV, guide, multi-view and watch parties
```

## Demo channels

For app review, [review.m3u](public/review.m3u) exposes the eight-second, silent
[coastal clip](public/sea.mp4) as a single channel. After deployment, add
`https://nightglass.marcdown.dev/review.m3u` as an M3U source in Nightglass, leave the guide
blank and open Lune in Live. On Google Play for TV, close the playback offer before adding the sample. Lune needs no provider account, trial or purchase.

Nightglass plays the viewer's own sources. The site illustrates playback with five fictional channels
drawn on `<canvas>` elements by `src/tv/scenes.ts`. Their schedule repeats every 24 hours in the
visitor's local time (`schedule.ts`). The demo uses no external video streams.

**Lune** shows three shots from [Acadia B-Roll: Coastal Scenery](https://npgallery.nps.gov/AssetDetail/6fc09aec-7fc2-47ed-b8cc-e1b10861dd3e)
(NPS Video, public domain). Each screen plays the local clip at its own pace. During startup
or when video is unavailable, `src/tv/lune.ts` draws a still from the same sunset shot.
Both use a centred crop to fill the screen without stretching the image.

Download the original 1920 × 1080 MP4 from the catalogue. From `site/`, use FFmpeg with
libx264 and libwebp to rebuild the clip and still. The script checks the original file's SHA-256.

```sh
bash scripts/render-sea.sh /absolute/path/to/broll_coastalscenery.mp4
ffprobe -v error -show_entries stream=codec_name,width,height,duration,nb_frames public/sea.mp4
```

Expect a single H.264 stream, 1280 × 720, 192 frames over eight seconds. Check playback on
wide and narrow screens, then block the MP4 and reload to check the still. The link preview
(`public/og.png`) captures the English page with that still at 1600 × 840 and 0.75 device scale.
Use frames from the original footage for Google Play screenshots.

## Licence service

The [Worker](worker/license.mjs) serves `/api/*` and `/buy`. Static assets serve the rest. It keeps trial
dates, licence hashes and pairing codes in D1 and signs what the apps store. Run
`node --test worker/license.test.mjs` to test without sending email or contacting a store.

Use [wrangler.sandbox.jsonc](wrangler.sandbox.jsonc) and `nightglass-sandbox.marcdown.dev` for
sandbox tests. The production host is `nightglass.marcdown.dev`. Keep secrets, price IDs and databases
separate. The sandbox price is `pri_01mapjnfbdapkb86mqga3adjhd`. Never reuse it for live payments.

- Apply [migrations](worker/migrations/0001_licenses.sql) before deploying:
  `npx wrangler d1 migrations apply nightglass-licenses --remote`.
- `TOKEN_KEY` is the private Ed25519 key that signs trials and licences. `TOKEN_PUBLIC` is its public half and
  is compiled into the app. Changing the pair locks out every installed build.
- `LICENSE_SECRET` derives licence keys from orders. Changing it makes old keys impossible to send again.
  Back up both secrets.
- For checkout, create a tax-inclusive Paddle one-time €4.99 price, fixed quantity one. Set `PADDLE_PRICE`,
  the public `PADDLE_TOKEN` and a read-only `PADDLE_API_KEY` for transaction, customer and adjustment data.
  When replacing a price, keep its ID in the comma-separated `PADDLE_PREVIOUS_PRICES`.
  The live `PADDLE_API_KEY` expires on 2027-12-20. Replace it before then or orders stop getting a key.
- Send `transaction.completed` to `/api/paddle` and set `PADDLE_WEBHOOK_SECRET`.
- Set `RESEND_API_KEY` for a verified support@marcdown.dev sender. In the sandbox, set `TEST_RECIPIENT`, which
  gets every message. `MAIL_FROM` replaces the sender there. Production does not need it, since marcdown.dev is verified in Resend.
- For [Play purchase verification](#google-play-purchases), set the Worker secret `GOOGLE_SERVICE_ACCOUNT`.
  Play can restore a TV purchase independently of the licence service.
- Set `SALES` to `sandbox` for the test host. Only use `live` after merchant approval, legal pages, checkout,
  email, activation and refund tests, and an explicit launch decision. Without it `/buy` says sales are closed.
  Trials and issued licences keep working.

The app checks its licence at launch and hourly. A full refund, a full credit or a chargeback revokes it.
A refund of tax alone or of part of the price does not. Service or
store errors leave existing access alone. A license is a bearer key and has no device quota.

### Google Play purchases

Enable the Google Play Android Developer API in the service account's Google Cloud project.
In Play Console, grant that account **View financial data** for Nightglass alone, with the
associated read-only app permissions. The [purchase check](worker/providers.mjs) reads the
`nightglass_tv_unlock` purchase. It needs no Cloud project role, release access or order management.

Pass the service account JSON to `npx wrangler secret put GOOGLE_SERVICE_ACCOUNT` on standard input
from the `site` directory. Keep it out of the checkout and logs. Verify a replacement key before
revoking an old one. A well-formed invalid purchase token should reach Google and be rejected.
An unavailable verifier returns HTTP 503. Check the [licence tests](worker/license.test.mjs)
for the expected results of active, pending, refunded and test purchases.

## Local license dashboard

Run `mise run admin` from the repository root. It opens a private link to a local server with **live data**.
Use `mise run admin --no-open` to print the link only. Keep the link private. Stop the server with Ctrl+C.
The admin files stay outside the deployed site. No app build is needed.

Install site dependencies with `npm ci` in this directory. Wrangler needs a Cloudflare login with D1 read
access and write access for gifts. In the operator's private directory `~/.local/share/nightglass-release/`,
`license-live.json` supplies the production `LICENSE_SECRET` and `paddle-live.json` supplies the read-only
`site_key`. Keep both files private. The browser receives no service credentials. Paddle outages leave
the D1 report available. Before deploying a changed trial schema, apply pending migrations to sandbox
and production from this directory after checking the list.

```sh
npx wrangler d1 migrations apply nightglass-licenses-sandbox --config wrangler.sandbox.jsonc --remote
npx wrangler d1 migrations apply nightglass-licenses --remote
```

Choose **Gift license**, give each friend a unique non-personal label such as `friend-01`, then create and
copy the key. Send it privately. Select an active gift label in the table to retrieve the same key.
A gift never bills, sends email or creates a Paddle order. It works while checkout is closed.
For direct downloads, enter the key under Playback access or pair a TV at the [activation page](https://nightglass.marcdown.dev/activate/).

Refresh for a new snapshot. License state and email delivery come from D1. A recorded order check is
not a sign of viewing activity. Paddle totals cover completed Nightglass transactions, by currency,
with net earnings after adjustments and separate approved refunds, credits and chargebacks.
The [distribution guide](../brain/architecture/distribution.md#license-reporting) defines the trial counts.
