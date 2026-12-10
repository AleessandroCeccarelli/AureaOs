<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Generated Icon Assets

Destination for reproducible icon exports and runtime packages derived from `../source/`.

Never edit generated files as masters. Record source version, build command/tool version, output sizes and validation results.

## Desktop Trash RGBA8 export

- Canonical sources: `../source/system/trash/{light,dark}/trash-{empty,half,full}.svg`.
- Generator: `tools/assets/render-trash-icons.sh`.
- SVG renderer: existing host-only `rsvg-convert`, shared with cursor-theme generation.
- PNG conversion: `tools/assets/png_to_rgba.py`, using only Python standard-library `zlib` and `struct`.
- Runtime output: `trash/trash-{light,dark}-{empty,half,full}-{size}.rgba`.
- Sizes: 64, 96, 128 and 192 pixels, covering 1x, 1.5x, 2x and 3x rendering for a 64-logical-pixel icon.
- Raw format: tightly packed, row-major RGBA8, no row padding; expected byte count is width × height × 4.
- The converter accepts only non-interlaced 8-bit RGBA PNGs up to 256 × 256 pixels, validates PNG chunk CRCs and decompression length, and supports PNG filters 0–4.
- The script records the renderer version and verifies each raw asset's exact byte length.

The Fedora KIWI `config.sh` hook runs this generator during ISO construction, installs all 24 RGBA8 outputs under `/usr/share/aureaos/human-interfaces/icons/generated/trash/`, and verifies each file's exact byte length before packaging. The generated outputs are not source masters and are not committed as editable artwork. The final image validator and physical boot remain required acceptance checks.\n\nRun from any working directory:

```sh
bash tools/assets/render-trash-icons.sh
```

Host tools:

- Fedora Linux 45: `sudo dnf install librsvg2-tools`
- Python 3 is required; the converter has no third-party Python package dependency.

This avoids a PNG decoder in the compositor runtime and reuses the SVG renderer already required by the cursor asset pipeline. Neither `rsvg-convert` nor librsvg is an AureaOS runtime dependency. The source-to-image build hook and compositor lookup path are integrated; visual validation on the final Live image is still pending.

## AureaOS launcher mark RGBA8 export

- Canonical source: `../source/system/aureaos-launcher-symbol.svg`.
- Generator: `tools/assets/render-launcher-mark.sh`.
- SVG renderer: host/build-only `rsvg-convert`.
- PNG conversion: `tools/assets/png_to_rgba.py` (Python standard library only).
- Runtime output: `launcher/aureaos-launcher-symbol-{96,128,192,256}.rgba`.
- Runtime path: `/usr/share/aureaos/human-interfaces/icons/generated/launcher/`.
- Raw format: tightly packed, premultiplied RGBA8; each file is validated against width × height × 4 bytes.
- The Fedora KIWI configuration runs the export and installs the four density variants. No SVG renderer or PNG decoder is needed by the compositor at runtime.

Run from any working directory with `bash tools/assets/render-launcher-mark.sh`. Fedora host build dependency: `sudo dnf install librsvg2-tools`; Python 3 is required.
