<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher relief

The Launcher uses an original, lightweight SVG relief inspired by the exterior
arcades and long horizontal profile of the Colosseum.

- Master: `colosseum-launcher-relief.svg`
- Intended surface: full Launcher panel, with the strongest architectural detail
  in its lower half; the upper area remains quiet for search and future app tiles.
- Direction: continuous facade from left to right.
- Appearance: monochrome, low-contrast emboss; no gold or blue tint.
- Runtime: generated 256 × 256 RGBA8 theme textures, stretched to the Launcher
  panel and composited above its neutral surface.
- Source reference: [Panoramic View of the Colosseum in Rome](https://commons.wikimedia.org/wiki/File:Panoramic_View_of_the_Colosseum_in_Rome.jpg),
  by Vacaped3, dedicated under CC0 1.0. The runtime SVG is an original
  architectural interpretation, not a copy of the photograph.

Regenerate with `bash tools/assets/render-colosseum-launcher.sh`.
