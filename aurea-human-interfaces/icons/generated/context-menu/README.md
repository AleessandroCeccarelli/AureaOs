# Desktop context-menu raster assets

Canonical editable masters:
- `aurea-human-interfaces/icons/source/system/context-menu/light.svg`
- `aurea-human-interfaces/icons/source/system/context-menu/dark.svg`

Generate the two RGBA8 runtime assets from the repository root:

```bash
bash tools/assets/render-context-menu.sh
```

The host requires `rsvg-convert` and Python 3:
- Fedora Linux 45: `sudo dnf5 install librsvg2-bin`
- Fedora: `sudo dnf install librsvg2-tools`

The SVG masters contain no baked text. The compositor overlays the four localized labels from the shared message catalog at runtime, so the base artwork is independent of the selected interface language.

The compositor loads the generated RGBA8 artwork once, on first menu use, and retains its OpenGL ES texture in the bounded desktop-artwork cache. For a development checkout, set the asset root before starting AureaOS:

```bash
AUREA_HUMAN_INTERFACES_ROOT="$PWD/aurea-human-interfaces" <aureaos-launch-command>
```

Installed packages place the contents of this Human Interfaces directory under `/usr/share/aureaos/human-interfaces`, which is the compositor default. The root can be overridden with `AUREA_HUMAN_INTERFACES_ROOT`. If the compositor has already attempted to open the menu while the generated files were missing, restart AureaOS after exporting them so the per-device cache retries the asset load.

The texture canvas is 256 × 256 pixels. The visible menu occupies the top-left 248 × 160 pixels; the remaining area is transparent. PNG alpha is premultiplied by the shared converter to match the compositor's OpenGL ES blend state. Localized labels are rendered as a separate transparent texture with the same geometry. The compositor scales the canvas for each output and clips it to that output. Generated binaries must be exported and visually inspected on Fedora before the menu can be considered validated.
