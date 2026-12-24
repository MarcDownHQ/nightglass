---
name: release
description: Cut a Nightglass app release through the version PR, tag, signed asset verification and GitHub publication. Use for an app release, a version tag or an explicit draft request.
---

# Release

An app release request includes publishing the verified draft. Respect a request to stop at a PR,
tag or draft. For a plugin contract release follow the [contract guide](../../../contract/README.md).
Pushing an app tag builds the release. Never move or reuse a bad tag. Ship the fix as the next patch.

## 0. What a release publishes

One [draft release](../../../.github/workflows/release.yml) covers all platforms. It includes the Windows installer, the
`.dmg` and the Mac update archive, the `.deb`, `.rpm`, Arch package (and its `.sig`) and AppImage, regular and migration APKs for both Android architectures,
`latest.json` (what installed copies read to update), and `SHA256SUMS` with its signature `SHA256SUMS.asc`
and the public key. The notes are the version's `CHANGELOG.md` section plus a fixed Downloads paragraph.
Publishing the draft is what makes installed copies offer the update.

## 1. Pre-flight

- Run `git fetch origin --tags`. Review `origin/master` and use a separate release worktree. Leave active worktrees intact.
- Check which changes reached master. Leave open PRs out unless their merge is also requested.
- Find the last app tag with `git describe --tags --abbrev=0 --match 'v*' origin/master`. Use a minor
  bump for a feature or visible change and a patch for fixes only.

## 2. Changelog and docs

- `CHANGELOG.md` `[Unreleased]` should cover every user-visible change. Compare it with
  `git log --format=%s v<last>..origin/master`. Entries are for people using the app, in English, under
  Added / Changed / Fixed / Removed. Anything a user must do by hand (uninstall first, re-enter a key) goes
  in bold at the top of its entry.
- Check both READMEs and the [brain](../brain/SKILL.md) against what ships. Run `python3 scripts/check-docs.py`.
- Fixes go in their own PR, or in the release PR below when they are only docs.

## 3. The release PR

Set `version` to the chosen X.Y.Z without a leading v. Create the worktree and change into the
directory printed by Worktrunk before running the version script.

```sh
wt switch --create "release-${version:?set the app version}" --base origin/master --no-cd
```

```sh
scripts/release.sh bump "$version"
git diff --stat
git commit -a -m "[release-$version] Version $version" -m "Decision: DEC-20261219-fed5e7"
```

The `Decision:` line cites the [versioning record](../../../brain/decisions/DEC-20261219-fed5e7-one-version-across-app-manifests.md),
which lists every file the bump writes, so the decision check accepts the release commit. If the bump
touches a file the record does not list, add it to the record in the same commit.

Open the PR titled `[release-<x.y.z>] Version <x.y.z>` with the changelog section as its body. The Release
workflow runs the frontend checks, Windows, macOS, Linux and Android builds and a packaging dry run.
Wait for all checks to pass, then merge.

## 4. Tag

Use `wt switch master --no-cd` to locate or create a clean master worktree. There, run
`git pull --ff-only origin master` and confirm HEAD is the intended release commit.
Run `scripts/release.sh tag` to check the version and changelog, create the app tag and push it.

## 5. Watch the Release workflow

```sh
tag="v${version:?set the app version}"
run=$(gh run list --workflow Release --event push --branch "$tag" --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "${run:?no Release run found for this tag}" --exit-status
gh release view "$tag" --json isDraft,assets --jq '.isDraft, .assets[].name'
```

Inspect failed jobs before retrying. Rerun a failed job only for a transient failure.
For a code change, fix master and use a new patch version. Leave a failed release unpublished.

## 6. Verify and publish

Check the notes, the full asset list above and the version and platform URLs in `latest.json`.
Verify the downloaded files against the repository's key from the release commit.
Run this from that checkout with `tag` set to the app tag.

```sh
(
  set -eu
  d=$(mktemp -d)
  trap 'rm -rf "$d"' EXIT
  gh release download "${tag:?set the app tag}" -D "$d"
  cmp nightglass-release-key.asc "$d/nightglass-release-key.asc"
  export GNUPGHOME="$d/gnupg"
  mkdir -m 700 "$GNUPGHOME"
  gpg --batch --import nightglass-release-key.asc
  cd "$d"
  gpg --batch --verify SHA256SUMS.asc SHA256SUMS
  sha256sum --check SHA256SUMS
  gpg --batch --verify ./*.pkg.tar.zst.sig ./*.pkg.tar.zst
)
```

If any check fails, keep the draft private and report the failure. For a draft-only request return
the draft URL. For a full release, confirm the verified draft still belongs to the intended tag and
that no newer release has overtaken it. Then publish and verify the public release.

```sh
gh release edit "$tag" --draft=false --latest
gh release view "$tag" --json isDraft,url,assets
```

Return the published URL. The Windows Defender submission remains a separate manual step
([app guide](../../../windows/README.md#defender-submissions)).
