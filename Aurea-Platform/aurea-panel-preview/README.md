# aurea-panel-preview

Developer tool. Renders the AureaOS notification toasts, notification center, Quick Settings and the volume /
brightness OSD to PNG, using the shared `aurea-panel-raster` drawing code, so shell
panels can be inspected without booting an image.

```
cargo run -p aurea-panel-preview -- /tmp/aurea-preview [raster-scale 1..8, default 2]
```

Needs `rsvg-convert` (Fluent glyphs) and the AureaOS UI font catalog under
`/usr/share/fonts/aureaos`. Set `AUREA_FONT_ROOT` to use another catalog root
during development.

## What is real and what is recomposed

Real: the toast, OSD, notification-center and Quick Settings builders
(`components/aurea-panel-raster`), plus the shared layout and token crates.
Font inventory and immutable font bytes come from `aurea-font-services`;
Rustybuzz shaping and Fontdue glyph rasterization are isolated in this
developer tool. The current adapter handles left-to-right preview copy; full
paragraph bidi itemization and multi-face grapheme fallback remain future
shared text-rendering work.

Recomposed here: the panel material, the wallpaper and Fluent glyph placement.
There is no GPU presenter, shadow or backdrop blur. The output is a faithful
preview of layout, text, colors and alpha handling — **not** a capture of
what the DRM/GLES presenter shows, and not a substitute for testing on
hardware.

Output size is 1366×768, the Lenovo 330-15AST reference panel.
