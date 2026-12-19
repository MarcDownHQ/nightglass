# DEC-20261219-a0c12b Tests against real services and Google's module are opt-in

**Kind** Rule

**Status** active

**Who** Guillaume Marchand started the optional integration tests. The maintainer extended the pattern to Widevine and network vectors.

**When** 2026-11-06

**What** Routine tests use synthetic data and local mocks. Tests that reach real IPTV servers, public DRM vectors or Google's module run only when an environment variable supplies them (NG_XTREAM, NG_EPG, NIGHTGLASS_NETWORK_TESTS, NIGHTGLASS_WIDEVINE_CDM and related), and the CDM download test is ignored by default.

**Why** CI and contributors have no provider accounts or module, and no test may contact a licence server or depend on a third-party service being up.

**Where** `windows/core/tests/integration.rs`

**Tests** `windows/core/tests/integration.rs`, `windows/core/tests/protected_streams.rs` and `windows/cdm-helper/tests/widevine.rs` skip their real-service cases without the variables.

**Evidence** d8b948b (2026-11-06) added optional integration tests against real servers. ab53d94 (2026-11-26) added public vectors behind NIGHTGLASS_NETWORK_TESTS with no licence server contacted. 72e0d5e (2026-11-26) gated the real module on NIGHTGLASS_WIDEVINE_CDM.

**Revisit** If CI gains a test account or a redistributable test CDM.
