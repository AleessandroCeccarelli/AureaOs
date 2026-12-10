<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal — text shaping and rasterization decision

**Status:** accepted for implementation  
**Date:** 10 December 2026  
**Scope:** `components/aurea-terminal-wayland`

## Decision

Use **COSMIC Text 0.19.0** as the first concrete text shaping and rasterization backend for Aurea Terminal. Keep it behind an Aurea-owned adapter in `font_backend.rs`; do not expose COSMIC Text types outside that module or make the terminal screen/runtime depend on it.

COSMIC Text provides advanced shaping through HarfRust, system font discovery and fallback through fontdb, and glyph rasterization through Swash. Its documented capabilities include bidirectional layout, ligatures, font fallback and color emoji. The dependency is MIT/Apache-2.0 dual-licensed. Pin the exact version when adding it to the manifest; update Cargo.lock through Cargo during the eventual integrated verification, never by hand.

## Required adapter design

The current `GlyphRasterizer::rasterize(grapheme, ...)` contract is a temporary monochrome prototype boundary, not a sufficient production text API. Shaping one grapheme independently cannot correctly model contextual shaping across a row, bidirectional runs or font fallback decisions over a sequence.

Before connecting COSMIC Text, replace that boundary with a row/run-oriented contract that:

- accepts a complete logical terminal row or contiguous style run, preserving cell coordinates and wide-cell continuation semantics;
- shapes complete Unicode text spans, never splitting UTF-8, combining sequences or emoji ZWJ sequences;
- preserves terminal cell advances and maps shaped glyph positions back to terminal columns; terminal ligatures must remain disabled unless a deliberate, cell-safe policy is designed;
- supports font fallback, bold/italic attributes, combining marks, CJK wide cells, bidirectional text and emoji presentation;
- returns bounded glyph images with explicit pixel format and alpha/color semantics, bearings and placement;
- preserves full-color Swash output instead of reducing color emoji to a monochrome coverage mask;
- uses a shared font system and raster cache per terminal window, not one font database/cache per cell;
- applies explicit cache and allocation limits, and returns typed errors rather than panicking or allocating without bounds.

The CPU compositor remains responsible for cell backgrounds, selection, cursor, underline/strike decorations, clipping and final RGBA composition. The font adapter owns font discovery, shaping, fallback and glyph image production. The Wayland layer owns only surface/buffer lifecycle and frame scheduling.

## Font policy

Use the system font database and deterministic fallback order. Prefer the configured terminal monospace family for text; use fallback faces only for missing glyph coverage. Emoji fallback must preserve color glyphs where available. Do not bundle or download fonts at runtime, and do not assume that a particular proprietary font is installed. A packaged AureaOS font set can be selected later through the system font configuration.

## Performance and safety

- Reuse one `FontSystem` and `SwashCache` per application/window.
- Cache shaped rows and rasterized glyphs using stable keys derived from text, style, font size, scale and font database generation.
- Bound cache memory and evict least-recently-used entries; cache pressure must not block Wayland dispatch.
- Shape/rasterize only changed visible rows where possible.
- Keep the existing 64 MiB frame ceiling and add independent limits for glyph dimensions, row length and font cache.
- Do not hold font-system/cache locks while dispatching Wayland events or performing PTY I/O.
- Font discovery or cache failures must degrade to a visible fallback glyph, never crash the terminal or compositor.

## Implementation order

1. Replace the per-grapheme monochrome trait with a row/run shaping contract and a color-capable glyph image type.
2. Implement the COSMIC Text adapter in `font_backend.rs`, keeping third-party types private.
3. Integrate the adapter with the bounded CPU compositor and preserve cell-to-pixel geometry.
4. Add explicit font configuration and fallback policy through AureaOS preferences.
5. Connect the frame pipeline to the native Wayland host only after text output, scaling and resource ownership are coherent.
6. Run the integrated build and test pass only when the complete rendering block is assembled.

## References

- [COSMIC Text API documentation](https://docs.rs/cosmic-text/0.19.0/cosmic_text/)
- [COSMIC Text 0.19.0 crate metadata and license](https://docs.rs/crate/cosmic-text/0.19.0)
- [COSMIC Text project README](https://github.com/pop-os/cosmic-text)

This decision selects the implementation backend; it does not claim that the dependency has already been added, that the adapter exists, or that the rendering path has been compiled or tested.
