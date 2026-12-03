<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Colosseum Launcher artwork

The Launcher background uses the original PNG photograph supplied in
`aurea-human-interfaces/external-resources/87126BA7-D698-4610-9AAC-00510AE16E32.png`.

- Canonical photograph: the original PNG in `external-resources/`
- SVG wrapper: `colosseum-launcher-relief.svg`
- The SVG references the PNG directly; it does not redraw, trace, recolor or
  replace the photograph with generated artwork.
- The compositor uses the rendered image as a full-panel Launcher background.
  The photograph is center-cropped to the square runtime texture and then
  fitted to the Launcher panel as a cover background.
- Light and dark themes use the same approved photograph. A restrained
  compositor opacity keeps Launcher content legible above the image.
- Runtime textures are generated as 256 × 256 RGBA8 and installed into
  `/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher`.

Regenerate the runtime texture with:

```bash
bash tools/assets/render-colosseum-launcher.sh
```
