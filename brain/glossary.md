# Glossary

| Term | Meaning in Nightglass |
| --- | --- |
| Provider | A type of source such as Xtream. Built-ins and Wasm components implement the same Rust trait. |
| Source | A saved instance of a provider with its own ID, name and settings. |
| Catalogue | The channels, films, series and optional guide data returned by a provider. |
| Live item | A channel paired with its source. Its local ID distinguishes subscriptions. |
| Variant | In a lineup, one of several feeds grouped under the same channel name. In HLS, a rendition of a stream. |
| EPG | Electronic programme guide. A normalized guide ID connects a channel to its programmes. |
| Catch-up | A provider supplies an earlier programme on request. Timeshift instead uses the player's local buffer. |
| WIT world | The WebAssembly Interface Types description of the imports and exports a component expects. |
| Relay | Local server that prepares a stream for the native player. It can serve a single viewer. |
| CDM | Content decryption module. Desktop hosts it in a helper process. Android uses system DRM. |
| View | A sync session's main player or one multi-view tile. |
| StreamRef | Cross-device channel description. Matching uses the provider ID and the provider's channel ID. |
| Pool | Bounded set of eligible live segments held for watch parties. |
| Programme time | The guide uses Unix seconds. A sync position uses the broadcaster's timestamp in milliseconds. |

## Sources

- [Provider](../windows/core/src/provider.rs), [core models](../windows/core/src/models.rs),
  [UI models](../windows/src/lib/models.ts), [WIT world](../contract/wit/provider.wit)
- [Relay](../windows/core/src/relay.rs), [pool](../windows/core/src/relay/pool.rs),
  [session messages](../windows/sync/src/protocol.rs)
