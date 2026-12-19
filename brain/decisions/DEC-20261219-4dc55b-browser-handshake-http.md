# DEC-20261219-4dc55b Requests can present a desktop browser's TLS handshake

**Kind** Rule

**Status** active

**Who** The maintainer, on the plugin-streams branch.

**When** 2026-11-19

**What** A Request may name Chrome, Edge, Firefox or Safari, and is then sent through wreq with that browser's TLS and HTTP/2 handshake. Without it the app's reqwest client is used. On Linux and Android reqwest uses rustls, elsewhere native-tls. wreq and wreq-util are pinned to exact release candidates.

**Why** Some servers refuse any client whose TLS handshake is not a browser's, whatever the headers. wreq links BoringSSL, whose libssl and libcrypto would shadow OpenSSL on Linux, and Android has no system OpenSSL.

**Where** `windows/core/src/http.rs#Browser` `windows/core/Cargo.toml`

**Tests** Unit tests in `windows/core/src/http.rs`. `windows/plugin-host/tests/example.rs` checks a browser handshake against a TLS echo service when NG_TLS_ECHO is set.

**Evidence** e29162b (2026-11-19) "Http: requests with a browser's handshake" explains the refusal and the rustls switch on Linux.

**Revisit** When wreq reaches a stable release, or servers stop fingerprinting TLS.
