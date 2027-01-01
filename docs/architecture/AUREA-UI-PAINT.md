<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — UI Paint -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# UI Paint — software painting shared by every application

- Status (1 January 2027): `Aurea-APIs/aurea-ui-paint` provides both single-face `TextFace` and catalog-backed `TextRunManager`. Panel Preview has been migrated to `TextRunManager` through an explicit RGBA8/BGRA8 adapter. Aurea Terminal's proportional window-chrome text has also moved to the shared run manager; its monospace grid renderer remains specialized. These integrations have not yet been compiled or tested. The compositor and remaining application drawing paths are still separate consumers. Nothing is verified on AureaOS or on hardware.
- Decision: the drawing that every window needs (rounded shapes, text) is a shared API, like the window model, so first-party and third-party applications draw the same way. It follows [App Window](AUREA-APP-WINDOW.md): an application paints into the `Frame` that `aurea-app-window` takes.

## What it is

| Piece | Responsibility |
|---|---|
| `Canvas` | Drawing over premultiplied BGRA bytes (the frame format of `aurea-app-window`). Positions and sizes are logical `f32` pixels; the canvas multiplies by the whole-number device scale. `clear`, `fill_rect`, `fill_rounded_rect` (each corner its own radius, so tab and title-bar shapes exist), `stroke_rounded_rect`, `blend`, `set_clip`. Edges are anti-aliased from the distance to the shape's edge at any scale; translucent colours blend over what is there and over nothing (premultiplied). |
| `Color`, `Rect`, `Radii` | Plain values. Colours are straight alpha. |
| `TextFace` | One font face at one size: `measure`, `fit` (ellipsis), `draw` (HarfRust shaping, Swash glyphs cached per scale, coloured emoji glyphs drawn in their own colours). `TextFace::system` takes the primary face of the shared font catalog (`aurea-font-services`), or a named family. |
| `TextRunManager` | Whole-grapheme face resolution against one immutable shared catalog generation. It applies Unicode emoji/text presentation, verifies shaped coverage with HarfRust, groups adjacent same-face graphemes, and shapes/rasterizes each resulting run through the modular text engine. |

## What it is not

- No theme values. Colours, radii and shadows come from the AureaOS tokens in `aurea-human-interfaces`; an application resolves a token and passes the `Color`. This crate never decides how AureaOS looks.
- No widgets. Buttons, menus and the sidebar are built on `Canvas` by the libraries that own them.
- No icons yet (Fluent SVG through `resvg`, as the Terminal does, is the next piece).

## Limits and open points

- Text is one line, left to right in the reading direction the shaper guesses; no line breaking, no selection, no caret, no text input. Bidirectional lines are shaped but not reordered for display.
- One face per `TextFace`: no font fallback, so a character the face lacks shows as the missing glyph. Catalog-backed `TextRunManager` resolves complete grapheme clusters through the shared fallback chain of `aurea-font-services`; script/language-aware segmentation and bidi visual ordering remain open.
- No hinting, no sub-pixel (LCD) antialiasing, no synthetic bold or italic.
- No shadows or blur, no gradients, no images. Drop shadows and acrylic belong to the compositor materials in the design tokens.
- CPU only.

## Migration

Panel Preview and Aurea Terminal's proportional chrome text are migrated consumers. The Terminal's monospace grid renderer, Conspectus and the compositor/application drawing paths remain separate integration slices and must preserve their own layout and interaction contracts.
