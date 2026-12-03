<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher artwork

The Launcher uses the approved original Colosseum image as its artwork.
The image is embedded directly in `colosseum-launcher-relief.svg`; it is not
redrawn as vector arches or reconstructed from geometric shapes.

- Master visual: the original monochrome white-stone Colosseum relief
- SVG wrapper: `colosseum-launcher-relief.svg`
- The source image keeps its panoramic 1495:912 proportions and transparency.
  It is placed in the lower portion of a square transparent SVG canvas so the
  existing square RGBA snapshot loader can consume it without stretching the
  monument itself.
- The compositor draws the square canvas at a square destination size, keeps
  the artwork centered, and anchors it to the bottom of the Launcher panel.
  This preserves the image's proportions and leaves the upper Launcher area
  available for search and application entries.
- Light and dark themes use the same approved image. The compositor controls
  its subtlety through the Launcher artwork opacity.
- Runtime textures are generated as 256 × 256 RGBA8 and installed into
  `/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher`.

Regenerate the runtime texture with:

```bash
bash tools/assets/render-colosseum-launcher.sh
```
