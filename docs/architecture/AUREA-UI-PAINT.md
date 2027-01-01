<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — UI Paint -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# UI Paint — software painting shared by every application

- Status (1 January 2027): `Aurea-APIs/aurea-ui-paint` provides both single-face `TextFace` and catalog-backed `TextRunManager`. Panel Preview and Aurea Terminal now acquire production font catalogs through `aurea-font-client::FontCatalogSnapshot` and watch for live generation changes; Terminal rebuilds grid and chrome typography at a frame boundary, while Panel Preview invalidates its bounded text-manager cache. The compositor and remaining application drawing paths are still separate consumers. These integrations have not yet been compiled or tested. The compositor and remaining application drawing paths are still separate consumers. Nothing is verified on AureaOS or on hardware.
- Decision: the drawing that every window needs (rounded shapes, text) is a shared API, like the window model, so first-party and third-party applications draw the same way. It follows [App Window](AUREA-APP-WINDOW.md): an application paints into the `Frame` that `aurea-app-window` takes.

## What it is

| Piece | Responsibility |
|---|---|
| `Canvas` | Drawing over premultiplied BGRA bytes (the frame format of `aurea-app-window`). Positions and sizes are logical `f32` pixels; the canvas multiplies by the whole-number device scale. `clear`, `fill_rect`, `fill_rounded_rect` (each corner its own radius, so tab and title-bar shapes exist), `stroke_rounded_rect`, `blend`, `set_clip`. Edges are anti-aliased from the distance to the shape's edge at any scale; translucent colours blend over what is there and over nothing (premultiplied). |
| `Color`, `Rect`, `Radii` | Plain values. Colours are straight alpha. |
| `TextFace` | One font face at one size: `measure`, `fit` (ellipsis), `draw` (HarfRust shaping, Swash glyphs cached per scale, coloured emoji glyphs drawn in their own colours). `TextFace::system` takes the primary face of the shared font catalog (`aurea-font-services`), or a named family. |
| `TextRunManager` | Whole-grapheme face resolution against one immutable shared catalog generation. It can be built from `FontCatalogClient` through the renderer-neutral `FontCatalogProvider` contract or from a prevalidated `FontCatalogSnapshot`; the provider snapshot is paged and bounded before renderer state is created. `FontCatalogWatch` can atomically replace complete generations while renderers retain their previous immutable snapshot until a safe frame boundary. It applies Unicode emoji/text presentation, verifies shaped coverage with HarfRust, groups adjacent same-face graphemes, and shapes/rasterizes each resulting run through the modular text engine. |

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


## Shared session catalog integration

Application-facing text managers must be created from the session-owned
`FontCatalogProvider`, normally an `aurea_font_client::FontCatalogClient`
instance shared across the process. Do not call `FontCatalog::load_curated`
inside application rendering paths or independently scan a font directory.

`TextRunManager::from_provider(provider, size)` captures one
generation-consistent snapshot. It pages metadata in batches of at most 64,
caps the snapshot at 512 faces, opens each face through the provider, checks
that every returned face belongs to the captured generation, and builds the
private renderer snapshot before drawing. The canonical primary face ID is returned by the service together with its catalog generation; an explicit family override is resolved within that same snapshot.
The renderer does not own licensing/provenance metadata; the catalog service
remains authoritative for that information.

The provider snapshot is intentionally created outside frame rendering. `FontCatalogSnapshot` also preserves curated emoji roles, variation metadata and stable face identities while omitting filesystem paths. A
catalog invalidation means the application builds replacement renderer state
from the latest generation and swaps it at a safe UI boundary; an existing
renderer continues using its immutable snapshot until then. `FontCatalogWatch`
performs the complete reload and atomic snapshot publication off the frame path.
