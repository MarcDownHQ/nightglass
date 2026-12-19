# DEC-20261219-5b8fbf The source key lives with the operating system or in app-private storage

**Kind** ADR

**Status** active

**Who** Guillaume Marchand chose DPAPI and the macOS keychain. mirecalu added the Android key file. The maintainer moved the Linux key into Secret Service and added the macOS permission step.

**When** 2026-11-06

**What** The sources file is sealed for the current user: with DPAPI on Windows, otherwise with ChaCha20-Poly1305 and a data key kept in the login keychain on macOS, the desktop keyring on Linux and the app's private storage on Android. macOS debug builds keep the key in a file only the user can read. macOS release builds look the key up silently at launch and explain before asking for access.

**Why** Sources hold provider passwords and must never be stored in plain text. Every unsigned debug rebuild would make the keychain ask for a password again. Android has no keychain a plain app can use without a UI, and a backup of the sources file alone is useless without the key. On Linux an unreachable keyring fails the load rather than replacing the key.

**Where** `windows/src-tauri/src/sources.rs#protect` `windows/src-tauri/src/sources.rs#stored_key` `windows/src-tauri/src/sources.rs#secret_service_key` `windows/src-tauri/src/sources.rs#keychain_prepare` `windows/src-tauri/Cargo.toml`

**Tests** Unit tests in `windows/src-tauri/src/sources.rs`, `windows/scripts/test-keyring.sh` for Secret Service in a private session, and `windows/src/lib/keychain.test.ts`.

**Evidence** d8b948b (2026-11-06) encrypted sources with DPAPI. c1b4491 (2026-11-09) used a keychain key on macOS and a 0600 file in development. 92cb48c (2026-11-14) added the Android key file. 2ad6e4c (2026-11-19) "sous Linux, la clé de chiffrement dans le trousseau du bureau" (the key in the desktop keyring on Linux). 9b2568e (2026-12-14) confined Secret Service tests to a private session. 48a8e0a and b66fcca (2026-12-18) separated the Keychain lookup and explained it before macOS asks.

**Revisit** If a platform offers a keystore without prompts, or sources stop holding credentials.

**Alternatives** None recorded in the history. A viewer passphrase or plain storage were never used.

**Consequences** A locked or missing keyring leaves the source list empty until the key is available, a macOS update can ask for Keychain approval again, and tests must never reach the desktop keyring.
