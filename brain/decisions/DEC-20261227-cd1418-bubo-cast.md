# DEC-20261227-cd1418 Cast live channels from Linux to a paired Bubo TV

**Kind** ADR

**Status** active

**Who** The maintainer chose casting existing Nightglass channels as well as a separate Bubo receiver plugin. The integration agents chose a Linux desktop helper and the Nightglass agent chose a second, private relay with a separate confirmation step.

**When** 2026-12-27

**What** Require a viewer to choose a paired TV for the current live channel. Resolve through the provider in Rust after checking sharing permission. Reject protected channels and any resolved playback that fails poolable, including DRM and extra tracks. Recheck the selection, catalog and locks before starting the helper. Send only the loopback relay address on stdin with pooling off. Bound list output to 64 KiB, listing to five seconds, resolution and startup to 15 seconds each and graceful helper shutdown to one second. Refuse a handoff or another cast if the private relay still has requests after its five-second wait. Recheck them on retry.

**Why** A TV should receive media without getting a provider account, signed link or permission to join a watch party. A late reply must not send a different channel. The helper owns pairing and transport and can be installed independently.

**Where** `brain/impact.json` `windows/core/src/relay.rs#Retirement` `windows/core/src/lib.rs` `windows/src-tauri/Cargo.toml` `windows/src-tauri/src/lib.rs#merge_headers` `windows/src-tauri/src/lib.rs#stop_for_move` `windows/src-tauri/src/cast.rs#resolve` `windows/src-tauri/src/cast.rs#relay_to_tv` `windows/src/lib/store.svelte.ts#prepareCast` `windows/src/lib/cast.svelte.ts#Cast` `windows/src/lib/CastDialog.svelte` `windows/src/lib/DesktopShell.svelte` `windows/src/lib/LiveDetails.svelte` `windows/src/lib/PlayerScreen.svelte` `windows/src/lib/fr.ts`

**Tests** `windows/src-tauri/src/cast/tests.rs#handoff_stays_blocked_until_an_outstanding_cast_request_finishes` `windows/src-tauri/src/cast/tests.rs#passes_only_private_relay_on_stdin_then_stops_on_eof_and_retires_it` `windows/src-tauri/src/cast/tests.rs#respects_protection_provider_veto_and_resolved_stream_policy` `windows/src/lib/cast.svelte.test.ts`

**Evidence** The maintainer selected two-way integration on 2026-12-27. Bubo supplies the sender CLI, browser pairing and receiving provider in its own project. See the [viewer guide](../../windows/README.md#cast-to-a-bubo-tv-on-linux).

**Revisit** When Bubo supports other native platforms, changes its helper protocol or can reuse an existing playback connection.

**Alternatives** Giving Bubo a provider URL would expose source credentials. Nearby handoff requires the receiver to resolve its own copy of the channel. Embedding the Bubo transport would couple both builds.

**Consequences** Local playback continues and the provider may count another connection. The sender needs the helper installed and a paired TV. Switching players, losing access or leaving the desktop shell stops the cast. The receiver plugin can veto onward casting through the existing sharing contract.
