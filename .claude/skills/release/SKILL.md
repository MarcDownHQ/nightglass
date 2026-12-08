---
name: release
description: Cut a Nightglass release end to end - changelog and docs check, the version bump on a release branch and its PR, then the tag, the Release workflow and the draft GitHub release to review. Use when the user says "cut a release", "release", "tag vX.Y.Z", "ship a version", or "/release".
---

# Release

Everything between "the work is on master" and "the draft release is ready to publish". Pushing the tag
builds the release; a bad tag is never moved or reused, the fix ships as the next patch version.

## 0. What a release publishes

One draft GitHub release for every platform (`.github/workflows/release.yml`): the Windows installer, the
`.dmg` and the Mac update archive, the `.deb`, `.rpm`, Arch package (and its `.sig`) and AppImage, both Android APKs,
`latest.json` (what installed copies read to update), and `SHA256SUMS` with its signature `SHA256SUMS.asc`
and the public key. The notes are the version's `CHANGELOG.md` section plus a fixed Downloads paragraph.
Publishing the draft is what makes installed copies offer the update.

## 1. Pre-flight

- `master` checked out in the main checkout, clean, level with `origin/master`.
- Anything still on an open PR is not in this release: merge it first or leave it out on purpose.
- Last version: `git describe --tags --abbrev=0 --match 'v*'`. Next one: minor for a feature or visible
  change, patch for fixes only. A plugin contract change follows `contract/`'s own versioning, not this.

## 2. Changelog and docs (against `git log v<last>..master`)

- `CHANGELOG.md` `[Unreleased]` covers every user-visible change since the last tag: compare it with
  `git log --merges --format=%s v<last>..master`. Entries are for people using the app, in English, under
  Added / Changed / Fixed / Removed. Anything a user must do by hand (uninstall first, re-enter a key) goes
  in bold at the top of its entry.
- `README.md` and `windows/README.md` still describe what ships.
- Fixes go in their own PR, or in the release PR below when they are only docs.

## 3. The release PR

```sh
wt switch --create release-<x.y.z>          # its own worktree, from master
scripts/release.sh bump <x.y.z>             # dates [Unreleased], sets the version in the 5 files
git commit -am "[release-<x.y.z>] Version <x.y.z>"
```

Open the PR titled `[release-<x.y.z>] Version <x.y.z>` with the changelog section as its body. The
Windows, macOS, Linux and Android workflows run on it, and so does Release (everything but publishing):
wait for all of them, then merge.

## 4. Tag

```sh
git switch master && git pull --ff-only
scripts/release.sh tag                      # checks the version and the changelog, tags v<x.y.z>, pushes it
```

## 5. Watch the Release workflow

```sh
run=$(gh run list --workflow Release --event push --branch v<x.y.z> --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$run" --exit-status
gh release view v<x.y.z> --json isDraft,assets --jq '.isDraft, .assets[].name'
```

A failing job: `gh run view "$run" --log-failed`. `gh run rerun "$run" --failed` only helps with a transient
failure (a runner, the network), since it runs the code at the tag. Anything else is fixed on `master` and
released as the next patch; the dead tag stays, its draft (if any) is deleted.

## 6. Hand the draft over

The draft stays private. Check its notes and assets, verify the checksums once:

```sh
d=$(mktemp -d) && gh release download v<x.y.z> -D "$d" -p 'SHA256SUMS*' -p '*.asc' -p '*.AppImage'
GNUPGHOME=$(mktemp -d) sh -c "gpg -q --import $d/nightglass-release-key.asc && gpg --verify $d/SHA256SUMS.asc $d/SHA256SUMS"
(cd "$d" && sha256sum --check --ignore-missing SHA256SUMS)
```

Then give the user the draft's URL. Publishing it is theirs to do, as is declaring the Windows installer to
Microsoft afterwards (`windows/README.md`, "Faux positif Defender").

## Done when

The tag is pushed, the draft release has every asset, the checksums verify, and the user has its URL.
