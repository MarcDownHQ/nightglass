# DEC-20261219-cf8d8c The CDM interface is ported from Chromium's BSD header

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-26

**What** nightglass-cdm ports only the parts of Chromium's content_decryption_module.h it uses (CDM interface 10, host interface 10, module version 4) and reaches the C++ classes through their vtables. The header's BSD-3-Clause licence ships in windows/licenses/chromium-cdm.txt.

**Why** Google's module implements Chromium's published interface. The header is BSD-licensed, so a port with its notice can live in the MIT app.

**Where** `windows/cdm-helper/src/ffi.rs` `windows/licenses/chromium-cdm.txt`

**Tests** `windows/cdm-helper/tests/widevine.rs` loads the real module when NIGHTGLASS_WIDEVINE_CDM is set.

**Evidence** 3c3157c (2026-11-26) "CDM: Chromium's interface ported to Rust, loading Google's library" added the port and the licence file. ab53d94 (2026-11-26) cited it in the third-party notices.

**Revisit** When Google's module requires a newer CDM interface.
