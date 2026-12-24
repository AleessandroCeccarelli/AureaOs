# aurea-panel-preview

Developer tool. Renders the AureaOS notification toasts, notification center, Quick Settings and the volume /
brightness OSD to PNG, using the shared `aurea-panel-raster` drawing code, so shell
panels can be inspected without booting an image.

```
cargo run -p aurea-panel-preview -- /tmp/aurea-preview [raster-scale 1..8, default 2]
```

Needs `rsvg-convert` (Fluent glyphs) and the AureaOS UI font at
`/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf` — on a development
machine, link it from `Aurea-Design/fonts/source/google-fonts/noto-sans/`.

## What is real and what is recomposed

Real: the toast, OSD, notification-center and Quick Settings builders
(`components/aurea-panel-raster`, the same crate the compositor presents), plus
the shared layout and token crates. Only glyph rasterization is still loaded
from the compositor sources (`render/text*`, see `build.rs`) as a temporary
text painter until the shared font service exists.

Recomposed here: the panel material, the wallpaper and Fluent glyph placement.
There is no GPU presenter, shadow or backdrop blur. The output is a faithful
preview of layout, text, colors and alpha handling — **not** a capture of
what the DRM/GLES presenter shows, and not a substitute for testing on
hardware.

Output size is 1366×768, the Lenovo 330-15AST reference panel.
