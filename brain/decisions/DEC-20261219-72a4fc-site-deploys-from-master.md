# DEC-20261219-72a4fc The site deploys from master to Cloudflare with Wrangler

**Kind** ADR

**Status** active

**Who** The maintainer, in PR #87.

**When** 2026-12-13

**What** The Site workflow builds every PR and push that changes `site/` outside Markdown, or the workflow itself. Only a build on master runs wrangler deploy, which serves dist/ as static assets on nightglass.marcdown.dev, and only that step receives CLOUDFLARE_API_TOKEN.

**Why** unknown: the commit has no message. The workflow keeps the token out of PR builds and ties the live site to reviewed master. Markdown-only edits stopped deploying in 3a648c4.

**Where** `.github/workflows/site.yml` `site/wrangler.jsonc`

**Tests** `.github/workflows/site.yml` builds every site PR before anything can deploy.

**Evidence** ab09351 (2026-12-13) "Deploy Nightglass site changes from master with Wrangler", merged as PR #87 "Deploy the Nightglass website from master with Cloudflare Workers". 3a648c4 (2026-12-14) "skip site deployments for docs".

**Revisit** If the site needs a preview deployment per PR.

**Alternatives** Not recorded. A local wrangler deploy remains possible, as the site README describes.

**Consequences** An app release needs no site deployment, and a site change goes live only after it merges.
