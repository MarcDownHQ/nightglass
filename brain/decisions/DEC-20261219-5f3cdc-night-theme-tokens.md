# DEC-20261219-5f3cdc One night palette as CSS tokens

**Kind** Rule

**Status** active

**Who** Guillaume Marchand replaced the neon theme, in a commit co-authored with Claude. The maintainer later added the lit focus tokens and NG Sans.

**When** 2026-11-08

**What** `app.css` defines the palette as custom properties on `:root`: a dark background, slightly lighter surfaces, fine white borders, one cool accent reserved for selection, progress and primary actions, plus live, favourite and lit-focus colours, radii and the font stacks. Every interface uses these tokens, and the older neon names remain as aliases until the screens move off them. The page is transparent where the native video sits under it.

**Why** The neon look with halos was dropped for a calm dark palette with a single accent, so that video stays central and the accent marks only what is selected or primary. Tokens keep the three interfaces in one style.

**Where** `windows/src/app.css`

**Tests** No automated check. `windows/src/app.css` holds the values, and DESIGN.md lists them.

**Evidence** 00bf6c6 (2026-11-08) "Refonte, lot 1 : style nuit et navigation à gauche" (redesign, batch 1: night style and left navigation), whose body records abandoning the neon for a calm dark palette with one accent. 160118a (2026-12-13) "Refresh typography, shared controls and localized dates". DESIGN.md, Night theme and Rules 1 and 2.

**Revisit** If a light theme or user-chosen accent is added, or once no screen uses the old neon names.
