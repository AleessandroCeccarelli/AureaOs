# aurea-panel-preview

Developer tool. Renders the AureaOS notification toasts and the volume /
brightness OSD to PNG, using the compositor's own raster code, so shell
panels can be inspected without booting an image.

```
cargo run -p aurea-panel-preview -- /tmp/aurea-preview
```

Needs `rsvg-convert` (Fluent glyphs) and the AureaOS UI font at
`/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf` — on a development
machine, link it from `Aurea-Design/fonts/source/google-fonts/noto-sans/`.

## What is real and what is recomposed

Real (loaded by path from `aurea-compositor`, never copied into the repo):
the text rasterizer (`render/text*`) and the toast/OSD content builders
(`artwork/snapshots/{text_canvas,notifications}.rs`), plus the shared layout
and token crates.

Recomposed here: the panel material, the wallpaper and Fluent glyph placement.
There is no GPU presenter, shadow or backdrop blur. The output is a faithful
preview of layout, text, colors and alpha handling — **not** a capture of
what the DRM/GLES presenter shows, and not a substitute for testing on
hardware.

Output size is 1366×768, the Lenovo 330-15AST reference panel.
