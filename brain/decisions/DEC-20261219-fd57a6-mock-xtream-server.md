# DEC-20261219-fd57a6 A mock Xtream server serves open films for on-demand testing

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-04

**What** `windows/scripts/mock-xtream.py` is a small local Xtream Codes server that lists Blender Foundation open films (CC BY) as movies and as a series and redirects their streams to download.blender.org.

**Why** The live test service only served live TV, so the Movies and Series screens needed an on-demand source (script docstring). Openly licensed content keeps real provider data out of tests.

**Where** `windows/scripts/mock-xtream.py`

**Tests** No automated check. The testing guide names `windows/scripts/mock-xtream.py` for manual runs.

**Evidence** a624496 (2026-11-04) added it with the first Movies and Series screens. a950689 (2026-11-09) moved it to windows/scripts when the SwiftUI app was retired.

**Revisit** If an automated integration test needs an on-demand source.
