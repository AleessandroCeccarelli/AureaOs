<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher relief

The Launcher artwork is currently a self-contained SVG vector illustration.
It uses a panoramic 1024 × 768 viewBox, with three arcaded levels and a
monochrome stone-relief treatment. The vector source is intentionally kept
self-contained so it can be previewed by standard SVG viewers without
external files or embedded raster payloads.

- Master artwork: `colosseum-launcher-relief.svg`
- Composition: a wide façade spanning the Launcher, with the upper Launcher
  area kept clear for search and application entries.
- Appearance: neutral monochrome relief, suitable for both light and dark
  themes.
- Runtime textures are generated as 256 × 256 RGBA8 and installed into the
  image under
  `/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher`.

Regenerate the textures with:

```bash
bash tools/assets/render-colosseum-launcher.sh
```

The embedded-raster experiment was removed because it produced an invalid
preview in common SVG viewers. The current vector illustration is the known
valid source; a photo-derived replacement should only be introduced after
the exact approved source image can be embedded and validated end-to-end.
