# DEC-20261219-34d05d Report incomplete scans and avoid recursive fingerprint matches

**Kind** Rule

**Status** active

**Who** The maintainer approved the shared audit fixes. Codex selected the ten-second budget and limited the ignore exception to fingerprint lines.

**When** 2026-12-19

**What** Allow ten seconds per Semgrep rule and file. Keep running other rules after a timeout. Report timeouts and partial parses as coverage warnings. Fail on findings, unexpected diagnostics, invalid configuration or broken reports. Betterleaks keeps its default rules and exempts fingerprint lines only in the root ignore file.

**Why** A slow rule on large Rust files interrupted the weekly audit. A fingerprint ending in a five-digit line number can itself look like a password and generate another finding at each merge.

**Where** `.betterleaksignore` `.repo/security.py` `.repo/betterleaks.toml` `.repo/baseline.json`

**Tests** `.repo/scan` checks the committed branch or full history. `mise-tasks/audit` runs the full scan.

**Evidence** The [shared tests](https://github.com/Arzaroth/skills/blob/074beb5360cc533e79bd974afbd54c253149a78a/skills/new-repo/scripts/test_baseline.py) check warning severity, findings and failure exits. A synthetic Git history reproduced the false match while retaining detections outside the exception.

**History** The reviewed matches in `.betterleaksignore` are specific to their original commits and lines. The workflow references a public GPG fingerprint. The playback tests use Axinom’s published demo tokens. The French and Thai translations label the password field and the Show and Hide actions and the handoff test passes a dummy value. Review new matches individually.

**Revisit** Investigate recurring coverage gaps and retest warning codes when the pinned scanners change.
