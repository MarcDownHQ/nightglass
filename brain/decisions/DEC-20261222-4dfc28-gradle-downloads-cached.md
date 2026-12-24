# DEC-20261222-4dfc28 Gradle downloads cached

**Kind** Rule

**Status** active

**Who** The maintainer asked for faster pull request checks without weaker guarantees. The agent chose the design.

**When** 2026-12-22

**What** The Android jobs restore Gradle's downloaded modules from a cache keyed by the Gradle files. Only the aarch64 job of a push to master writes it, after the Play tests have resolved their libraries.

**Why** Maven Central answered 429 to the runners, and every failed Android build in the sample stopped at the same Kotlin dependency. A rerun was the only way out.

**Where** `.github/workflows/android.yml`

**Tests** No automated check. The conditions of the save step in `.github/workflows/android.yml` carry the rule.

**Evidence** 17 of 220 Android jobs between 2026-12-11 and 2026-12-20 failed in the build step and the 16 logs read all show the 429, for example in [run 50640376338](https://github.com/MarcDownHQ/nightglass/actions/runs/50640376338). The modules take 433 MB of the 10 GB cache quota.

**Revisit** If the cache quota runs short or Gradle dependency verification is added.
