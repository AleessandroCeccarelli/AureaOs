<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher relief

The Launcher relief is derived directly from the approved Colosseum image. It
is not reconstructed from hand-authored generic arches or repeated vector
shapes.

- Master artwork: `colosseum-launcher-relief.svg`
- The SVG is an image container: it embeds the approved image-derived RGB
  artwork and its transparency mask. The monument's architectural detail is
  preserved from the approved visual rather than redrawn as approximate paths.
- Composition: the recognizable elliptical façade rises from the lower edge,
  with the near curved wall at left, the receding outer wing at right, three
  arcaded levels, and the damaged upper wall.
- The upper Launcher area remains visually clear for search and application
  entries.
- The appearance is neutral monochrome relief. The renderer creates a pale
  light-theme texture and a restrained darker neutral texture for dark theme.
- Runtime textures are generated at 256 × 256 RGBA8 and composited by the
  compositor's existing artwork path.

Regenerate the textures with:

```bash
bash tools/assets/render-colosseum-launcher.sh
```

The generated textures are build artifacts and are installed into the image
under `/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher`.
