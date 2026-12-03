<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher relief

The Launcher uses an original, lightweight SVG relief designed from the
approved AureaOS Launcher composition.

- Master: `colosseum-launcher-relief.svg`
- Composition: the recognizable curved Colosseum façade rises from the lower
  edge and continues horizontally from left to right.
- Clear space: the upper portion remains intentionally quiet for search and
  future application entries.
- Appearance: neutral monochrome embossed stone, with restrained highlights
  and shadows; no gold or blue tint is applied to the monument.
- Surface: the relief is intended to sit on the same neutral material as the
  Launcher and Dock in both light and dark themes.
- Runtime: generated 256 × 256 RGBA8 theme textures, stretched to the Launcher
  panel and composited above its neutral surface.

The SVG is an original vector interpretation of the approved visual direction,
not a raster copy of the preview image.

Regenerate with `bash tools/assets/render-colosseum-launcher.sh`.
