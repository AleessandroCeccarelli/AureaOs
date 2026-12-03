# Fluent System Settings raster assets

The canonical editable symbols are retained in the Fluent UI System Icons collection:

- `symbols/source/fluent-ui/Settings/SVG/ic_fluent_settings_24_regular.svg`
- `symbols/source/fluent-ui/Settings/SVG/ic_fluent_settings_24_filled.svg`

Generate the compositor-ready assets from the repository root:

```bash
bash tools/assets/render-settings-symbols.sh
```

The host requires `rsvg-convert` and Python 3. On Fedora Linux 45, install the renderer with:

```bash
sudo dnf5 install librsvg2-tools
```

The script creates 24, 36, 48 and 72 pixel variants for both Fluent weights. Each output is tightly packed premultiplied RGBA8, with no row padding. SVG parsing and PNG conversion happen only on the host; AureaOS does not add a runtime SVG renderer, font dependency, Cairo, or GLib dependency to the compositor.

The Fluent source collection retains its MIT license and attribution. Do not edit generated files by hand: change the canonical SVG or the exporter, then regenerate. Generated output must be visually inspected on Fedora before the Settings symbol is considered validated in the desktop.
