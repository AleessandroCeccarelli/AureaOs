<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal — text shaping and rasterization architecture

**Status:** backend selected (15 December 2026) and integrated behind a private `font_backend` module (HarfRust + Skrifa + Swash) in the Wayland adapter; unit-tested, not verified on AureaOS  
**Date:** 10 December 2026  
**Scope:** `components/aurea-terminal-wayland`

## Objective

Aurea Terminal needs production-quality text shaping and glyph rasterization without surrendering ownership of its terminal grid, rendering policy, visual identity or public interfaces to a third-party desktop or widget toolkit.

The text engine is an internal implementation detail. All external contracts must use Aurea-owned types. No third-party font-engine types may escape the private font backend module or become dependencies of the terminal screen/runtime APIs.

*Historical (superseded 18 December 2026):* when this evaluation was written no text backend dependency had been added. HarfRust, Skrifa and Swash are now declared in the `aurea-terminal-wayland` manifest and drive both the monospace terminal grid and the proportional UI font.

## Candidates under evaluation

### A. Integrated text engine: COSMIC Text 0.19.0

COSMIC Text is a standalone Rust text library, not the COSMIC desktop or compositor. Its documented feature set combines shaping (HarfRust), font discovery (fontdb), fallback, bidirectional layout, caching and optional Swash rasterization, including color emoji. It is the most integrated candidate and would reduce the amount of text infrastructure AureaOS must implement and maintain.

Trade-off: it brings its own higher-level buffer/layout model and policy. Aurea Terminal would need a carefully constrained adapter so that terminal cell geometry, cursor positions, selection, wide-cell continuations and row-based repaint remain authoritative. Its layout abstraction must not become the terminal's source of truth.

Reference: https://docs.rs/crate/cosmic-text/0.19.0

### B. Aurea-owned composition of focused libraries

A lower-level stack can combine:
- **HarfRust or Rustybuzz** for OpenType shaping;
- **fontdb** for installed-font discovery and face matching;
- **Swash** for glyph scaling and rasterization;
- **skrifa/read-fonts** for font metadata, metrics and glyph access where needed;
- **unicode-bidi** and **unicode-script** for bidirectional and script analysis;
- an Aurea-owned fallback resolver, row/run layout, glyph cache and cell mapping.

HarfRust is a Rust HarfBuzz port built on the Fontations/read-fonts direction and reports matching HarfBuzz v14.5.1. Rustybuzz is a mature Rust port with broad HarfBuzz compatibility, but its own crate documentation notes it is behind HarfBuzz and slower in its published performance comparison. The two shapers are alternatives, not dependencies to include together.

fontdb deliberately does not implement fallback; it provides font storage and matching. That means fallback policy and coverage selection would be AureaOS responsibilities. Swash exposes lower-level shaping and rasterization facilities, but using it does not remove the need to design a terminal-specific layout/fallback layer.

References:
- https://docs.rs/crate/harfrust
- https://docs.rs/crate/rustybuzz
- https://docs.rs/fontdb
- https://docs.rs/swash
- https://docs.rs/skrifa
- https://docs.rs/unicode-bidi

## Initial comparison

| Criterion | COSMIC Text | Aurea-owned composition |
|---|---|---|
| Advanced shaping | Integrated HarfRust | Select and integrate a shaper |
| Font discovery | Integrated fontdb | fontdb or an Aurea platform provider |
| Font fallback | Built-in policy | Must be designed and maintained by AureaOS |
| Bidirectional layout | Integrated | Must integrate bidi analysis and own row/run policy |
| Color glyph rasterization | Optional Swash path | Swash integration and format coverage must be verified |
| Terminal cell mapping | Adapter required | Native responsibility from the start |
| Cache and resource limits | Inspect and constrain library behavior | Full policy ownership, more implementation work |
| Dependency surface | Larger integrated abstraction | More focused crates, more integration boundaries |
| Long-term control | Adapter boundary, but library layout remains | Greater control; greater maintenance burden |

This is a qualitative architecture comparison, not a benchmark. Performance, color-font coverage (including COLRv1 and bitmap emoji), font fallback correctness, malformed-font behavior, MSRV, licensing and dependency-tree impact must be verified against exact crate versions before selection.

## Aurea Terminal requirements (non-negotiable)

The production backend must:

- accept a complete logical row or contiguous style/script run, preserving cell coordinates and wide-cell continuation semantics;
- shape complete text spans, never splitting UTF-8, combining sequences or emoji ZWJ sequences;
- preserve terminal cell advances and map shaped glyph positions back to terminal columns;
- keep terminal ligatures disabled unless a deliberate, cell-safe policy is designed;
- support font fallback, bold/italic attributes, combining marks, CJK wide cells, bidirectional text and emoji presentation;
- return bounded glyph images with explicit pixel format, alpha/color semantics, bearings and placement;
- preserve full-color glyph output where the selected rasterizer and font format support it;
- use a shared font database and raster cache per terminal application/window, not one instance per cell;
- enforce explicit cache, glyph-dimension, row-length and allocation limits;
- return typed errors and visible fallback glyphs rather than panic or crash on missing/corrupt fonts;
- keep font work and cache contention away from Wayland dispatch and PTY I/O.

The CPU compositor remains responsible for cell backgrounds, selection, cursor, underline/strike decorations, clipping and final RGBA composition. The font backend owns font discovery, shaping, fallback and glyph image production. The Wayland layer owns surface/buffer lifecycle and frame scheduling.

## Implemented architecture boundary

The Wayland presentation crate now contains `text_layout.rs`, an Aurea-owned row/run contract:
- bounded input runs (maximum 4,096 leading cells and 1 MiB UTF-8);
- explicit row, starting column, direction and homogeneous text style;
- single/double column spans without exposing continuation cells to the shaper;
- glyph output with 26.6 fixed-point placement, advance and UTF-8 cluster ranges;
- reverse mapping from complete output clusters to the originating leading-cell range;
- bounded glyph count and validation of returned bitmap dimensions/byte format;
- a private-backend-facing `TextShaper` trait with typed errors;
- a render-row adapter that groups contiguous cells by shaping style, skips hidden/continuation cells, preserves double-width spans and splits runs at explicit cell/byte limits;
- a row/run CPU renderer path that keeps backgrounds, cursor and decorations Aurea-owned, validates backend output before compositing and supports Alpha8/RGBA8 glyph images;
- a shaped snapshot-to-SHM pipeline entry point, separate from the still-supported prototype grapheme path;
- faint opacity applied consistently to monochrome and color glyph output.

The row/run contract is now connected to an optional CPU renderer and SHM pipeline path. The native application still uses the prototype grapheme path until a production `TextShaper` adapter is selected and wired. No font engine has been selected or implemented.

## Current implementation boundary

The current `GlyphRasterizer::rasterize(grapheme, ...)` contract is a temporary monochrome-oriented prototype boundary. It is not a production text API: shaping each grapheme independently cannot correctly model contextual shaping across a row, bidirectional runs or fallback decisions over a sequence.

The existing renderer's color-capable glyph image representation is a useful foundation, but it does not itself provide shaping, font fallback or proof of complete color-font format support.

Before connecting any backend, replace the per-grapheme trait with an Aurea-owned row/run contract. Keep third-party types private in the backend adapter.

## Evaluation sequence

1. ~~Inspect the current renderer, render plan and cell model to define the row/run boundary.~~ Done: the first Aurea-owned contract is in `text_layout.rs`; it still requires review during renderer integration.
2. Build a small, isolated technical comparison of COSMIC Text versus a focused HarfRust/Swash/fontdb composition. Do not connect either to the app yet.
3. Verify complex scripts, combining marks, CJK, bidi, emoji ZWJ sequences, color emoji formats, font fallback and malformed-font behavior.
4. Compare dependency count, MSRV, licenses, cache controls, allocation bounds and integration complexity against the AureaOS toolchain.
5. Select the backend only when it demonstrably satisfies the terminal-specific requirements with the least long-term risk.
6. Implement the Aurea-owned row/run contract and adapter.
7. Integrate with the bounded CPU compositor and preserve cell-to-pixel geometry.
8. Add font configuration and fallback policy through AureaOS preferences.
9. Connect the frame pipeline to the native Wayland host only after text output, scaling and resource ownership are coherent.
10. Run the integrated build and test pass only when the complete rendering block is assembled.

## Current recommendation

**Decision (15 December 2026):** the focused-library composition — HarfRust for shaping, Skrifa for font parsing and metrics, Swash for rasterization, with Fontique evaluated for fallback — is the selected backend. A terminal draws a fixed cell grid, so direct control over cell mapping, fallback and bounded caches matters more than the paragraph layout and bidi machinery of COSMIC Text. COSMIC Text stays a comparison reference and is not a dependency. All third-party types remain private behind `font_backend`; the row/run interface in `text_layout.rs` is the only contract the renderer sees.

Dependencies are added only together with the `font_backend` implementation, pinned to versions compatible with the workspace MSRV, and covered by tests for fallback, cell mapping, cache bounds and malformed fonts.
