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
The date, download links, sizes and checksums all come from that release. If JavaScript is disabled
or GitHub is unavailable, the table links to the permanent latest-release page. A new app release
requires no website edit or deployment.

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
[wave clip](public/sea.mp4) as a single channel. After deployment, add
`https://nightglass.marcdown.dev/review.m3u` as an M3U source in Nightglass, leave the guide
blank and open Lune in Live. On Google Play for TV, close the playback offer before adding the sample. Lune needs no provider account, trial or purchase.

Nightglass plays the viewer's own sources. The site illustrates playback with five fictional channels
drawn on `<canvas>` elements by `src/tv/scenes.ts`. Their schedule repeats every 24 hours in the
visitor's local time (`schedule.ts`). The demo uses no external video streams.

For **Lune**, `scripts/sea.cpp` simulates the waves and the moon's reflection. Only the water loops
every eight seconds. `lune.ts` preserves the sky and rocks in each shot, aligns the reflection with the
moon and animates the lighthouse. Each screen plays the local video at its own pace, including
replay and the mini player.

The site serves files directly from `public/`. To render the sea again, install g++, OpenMP,
single-precision FFTW and FFmpeg with libx264, then run this from `site/`.

```sh
bash scripts/render-sea.sh
```
