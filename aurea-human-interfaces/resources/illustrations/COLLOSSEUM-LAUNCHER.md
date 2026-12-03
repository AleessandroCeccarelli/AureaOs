<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher relief

The Launcher uses an original SVG bas-relief built specifically around the
recognizable architecture of Rome's Colosseum.

- Master: `colosseum-launcher-relief.svg`
- Silhouette: the near left end rises higher and the elliptical façade curves
  away toward the right, preserving the monument's distinctive perspective.
- Architecture: three superimposed arcade levels, engaged columns, continuous
  cornices, attic openings, and a weathered upper wall.
- Composition: the relief rises from the lower edge; the upper Launcher area
  remains clear for search and application entries.
- Appearance: neutral monochrome embossed stone, with restrained highlights
  and shadows; no gold or blue tint is applied to the monument.
- Surface: designed for the same neutral Launcher material in light and dark
  themes.
- Runtime: generated 256 × 256 RGBA8 theme textures, stretched to the Launcher
  panel and composited above its neutral surface.

Regenerate with `bash tools/assets/render-colosseum-launcher.sh`.
