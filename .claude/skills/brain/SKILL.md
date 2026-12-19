---
name: brain
description: Navigate, audit or update the Nightglass knowledge base. Use for questions about where a feature lives, why a design choice was made, onboarding or keeping the brain current after a change.
---

# Nightglass brain

Start with [Find by question](../../../brain/BRAIN.md#find-by-question). Use the
[architecture index](../../../brain/architecture/index.md) for implementation boundaries
and [feature index](../../../brain/features/index.md) for viewer behaviour. Use the
[glossary](../../../brain/glossary.md) for terms and [decisions](../../../brain/decisions/README.md)
for rationale. Check the relevant article's Sources when the answer depends on current behaviour.
Distinguish a proposal in the roadmap from a feature in the app. Check the changelog for the version
that shipped it.

## Update or audit

Compare the relevant implementation and tests with the article. To update after a branch,
start with `git diff --name-status origin/master...HEAD` and include uncommitted changes.
Follow the affected path across boundaries.

| Change | Check together |
| --- | --- |
| Models, providers or guide | Rust and TS models, source storage, guide IDs, catalogue refresh and replay |
| Plugin capability | WIT, bindings, old guests, host conversions, plugin example and contract guide |
| Player or layout | Desktop and Android backends, video placement, tile state, PiP and shell-specific controls |
| Watch parties | UI references, protocol and clocks, stream eligibility, repair and restreaming |
| Tests, packaging or website | Testing and distribution articles, workflow triggers, installation guides and release skill |

Correct drift on the same branch. Keep a single explanation for each behaviour and cross-link it.
For a new article, add its topic to the appropriate index and a real question to the root index.
End each article with `## Sources` linking directly to the relevant files. Record reasons for durable
decisions when known. Keep open questions in [TODO.md](../../../TODO.md).

Update the English guides and Unreleased section for changed viewer behaviour. Check off
delivered [roadmap](../../../ROADMAP.md) work. Run `python3 scripts/check-docs.py` from the root,
then verify any changed heading fragments and re-read the cited sources. Report what you checked
and any remaining uncertainty.
