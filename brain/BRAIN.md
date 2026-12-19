# Nightglass brain

Nightglass plays the viewer's own IPTV sources. The app for every platform lives in
[windows/](../windows/README.md). The [plugin contract](../contract/README.md) and
[product site](../site/README.md) have separate builds.

## Topics

| Start here | For |
| --- | --- |
| [Architecture](architecture/index.md) | Components, data flow, compatibility, tests and releases |
| [Features](features/index.md) | What a viewer does and which code handles it |
| [Glossary](glossary.md) | Identifiers, clocks and playback terms |
| [Decisions](decisions/README.md) | Constraints and the reasons behind them |
| [Design](../DESIGN.md) | Visual language and interaction across three interfaces |
| [Roadmap](../ROADMAP.md) and [TODO](../TODO.md) | Planned work and known limitations |
| [Changelog](../CHANGELOG.md) | What shipped in each version |

## Find by question

| Question | Read |
| --- | --- |
| Where does a click become a native player command? | [App boundaries](architecture/overview.md) and [Playback](features/playback.md) |
| Why does a channel show up twice, or have no guide? | [Sources and guide](features/sources.md) |
| Where are provider passwords, cached guides and favourites kept? | [Data and storage](architecture/storage.md) |
| Can an old plugin load? How do I add an optional capability? | [Plugin host and contract](architecture/plugins.md) |
| Why can the TV show a menu but the remote cannot reach it? | [Desktop, phone and TV](features/interfaces.md) |
| Why is the video cropped, black or in the wrong tile? | [Playback](features/playback.md) |
| Why must the first player stop before a second device can start? | [Playback handoff](features/playback.md#moving-playback-between-devices) |
| How does a guest find the same channel? When can peers exchange media? | [Watch together](features/sync.md) |
| Which tests need a real provider, a keyring or a Wasm target? | [Testing](architecture/testing.md) |
| Which tag publishes a plugin contract? What updates the download page? | [Distribution](architecture/distribution.md) |

## Check together

A change in one place often needs the others in the same row.

| Change | Check together |
| --- | --- |
| Models, providers or guide | Rust and TS models, source storage, guide IDs, catalogue refresh and replay |
| Plugin capability | WIT, bindings, old guests, host conversions, plugin example and contract guide |
| Player or layout | Desktop and Android backends, video placement, tile state, PiP and shell-specific controls |
| Watch parties | UI references, protocol and clocks, stream eligibility, repair and restreaming |
| Tests, packaging or website | Testing and distribution articles, workflow triggers, installation guides and release skill |

Follow the source links at the end of each article to verify details. When the implementation changes,
update the affected articles in the same branch. A roadmap proposal is not a shipped feature: check the
changelog for the version that shipped it. For changed viewer behaviour, update the English guides and
Unreleased, and check off delivered roadmap work. Keep open questions in [TODO](../TODO.md).
