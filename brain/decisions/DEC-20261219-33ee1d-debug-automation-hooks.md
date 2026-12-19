# DEC-20261219-33ee1d Debug builds read automation hooks from the environment

**Kind** Rule

**Status** active

**Who** Guillaume Marchand, with the Windows port.

**When** 2026-11-06

**What** runAutomation reads NG_SEED, NG_SECTION, NG_ACTIVE, NG_PLAY and NG_EXPAND through the automation command to seed sources, open a screen and tune a channel. The Rust command returns them only in debug builds.

**Why** The comment says the names match the macOS app, so one test setup drives both ports. brain/architecture/testing.md uses them to seed and tune a channel.

**Where** `windows/src/lib/automation.ts#runAutomation`

**Tests** No automated check. `windows/src/lib/automation.ts` documents each variable.

**Evidence** d8b948b (2026-11-06) created the hooks with the Windows port. 60299f2 (2026-11-24) seeds that wait for sign-in.

**Revisit** If the macOS naming is retired or a test harness replaces the hooks.
