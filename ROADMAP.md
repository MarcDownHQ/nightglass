# Roadmap

This roadmap records planned work and the decisions made so far.
See the [glossary](brain/glossary.md), [technical decisions](brain/decisions/README.md) and [open tasks](TODO.md).

## Protected playback when Windows or macOS refuses Widevine

On Windows and macOS, Verified Media Path (VMP) checks Google's Widevine module.
A service can refuse a license for a host it does not recognize as a browser. Possible symptoms
include HTTP 403, a service-specific error such as `MRDRM-609` or a license missing the expected keys.
We have yet to test this refusal. There is currently no fallback.

- [ ] Detect VMP refusals during playback for each service and distinguish them from other license errors.
- [ ] As a fallback, run Google's Linux module in a Linux guest bundled with the app. Use a user-mode
  emulator on Windows and a lightweight VM on macOS, speaking the native helper protocol
  (`Backend { program, args }` in `windows/drm`).
- [ ] Support the decoder path in the guest, returning decoded frames through shared memory.
- [ ] Show a clear message if neither the native module nor the fallback obtains a key.
