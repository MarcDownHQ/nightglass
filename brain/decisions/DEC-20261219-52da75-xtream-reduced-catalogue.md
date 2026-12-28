# DEC-20261219-52da75 Android keeps a reduced Xtream catalogue by default

**Kind** Rule

**Status** superseded

**Who** mirecalu, on the Android TV port.

**When** 2026-11-14

**What** The Xtream client can keep only French live categories, known US and Spanish ones, and video-on-demand categories of known platforms and sports in English, French or Spanish. It is on by default on Android and off elsewhere, and a setting overrides it.

**Why** Full Xtream catalogues are very large and small Android devices run short of memory. The category list reflects the platforms known in France.

**Where** `windows/core/src/xtream.rs#KNOWN` `windows/core/src/provider.rs#REDUCED`

**Tests** Unit tests in `windows/core/src/xtream.rs`.

**Evidence** 92cb48c (2026-11-14) "Android TV port" added the catalogue reduced to the platforms known in France, on by default on Android. brain/features/sources.md gives the memory reason.

**Revisit** If Android devices handle the full catalogue, or viewers outside France need other categories.
