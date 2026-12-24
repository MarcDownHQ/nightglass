# DEC-20261219-8b958b Secret Service tests run only inside a private Bubblewrap session

**Kind** Rule

**Status** active

**Who** The maintainer, on the isolate-keyring and live-first branches.

**When** 2026-12-14

**What** `windows/scripts/test-keyring.sh` refuses to run without Bubblewrap and runs the library tests in a sandbox with no host home, runtime sockets, display or network, where it starts its own bus and GNOME Keyring. The Linux job allows user namespaces only for a job-specific bwrap copy through a temporary AppArmor profile, removed on exit.

**Why** A separate session bus alone still leaves the desktop keyring files and control socket exposed (testing guide), so a test could reach the developer's real keyring. Ubuntu 24.04 restricts capabilities inside user namespaces, which the sandbox needs.

**Where** `windows/scripts/test-keyring.sh` `.github/workflows/linux.yml`

**Tests** `.github/workflows/linux.yml` runs `windows/scripts/test-keyring.sh` after the workspace tests.

**Evidence** 54ccac7 (2026-12-14) "keep unit and package smoke tests off the desktop keyring". 9b2568e (2026-12-14) "run Secret Service only inside a private Bubblewrap session". 8494f76 (2026-12-14) "allow private namespaces for the runner's temporary Bubblewrap binary".

**Revisit** If the Linux key moves out of the Secret Service.
