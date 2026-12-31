# DEC-20261219-f38ca5 Lune's sea is rendered offline as a seamless eight-second loop

**Kind** Rule

**Status** superseded

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/scripts/sea.cpp` simulates wind-driven deep water with FFTW, and `site/scripts/render-sea.sh` encodes the strip into `site/public/sea.mp4`. The Lune channel lays it under fixed sky and rock images and aligns the moon's reflection.

**Why** Quantizing the dispersion relation to multiples of the loop frequency makes the whole wave field repeat at the boundary (sea.cpp), so only the water loops while the sky and rocks stay still (site README). How the two backdrop images were made is not recorded.

**Where** `site/scripts/sea.cpp` `site/scripts/render-sea.sh` `site/public/sea.mp4` `site/public/lune.webp` `site/public/lune-square.webp`

**Tests** No automated check. Rerun `site/scripts/render-sea.sh` from site/ to regenerate the video.

**Evidence** 1da2d2d (2026-12-13) added the renderer and assets. 747a8dd (2026-12-13) "Keep Lune's waves continuous".

**Revisit** If the Lune scene changes.
