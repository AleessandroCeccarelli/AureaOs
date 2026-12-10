<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal — Text Backend Evaluation

**Status:** technical evaluation; no production backend selected  
**Date:** 10 December 2026  
**Scope:** Aurea Terminal row/run shaping and glyph rasterization  
**Branch:** `feature/aurea-terminal-development`

## Product and ownership boundary

AureaOS owns the terminal grid, cell geometry, line wrapping, cursor, selection, decorations, palette, clipping, frame composition, cache policy and public text-rendering contract. A third-party crate may provide narrowly scoped font primitives behind a private adapter. It must not become the owner of the Terminal UI or impose a general-purpose paragraph layout model on the terminal grid.

The current Aurea-owned contract in `components/aurea-terminal-wayland/src/text_layout.rs` accepts bounded, style-homogeneous cell runs and returns bounded glyph images with UTF-8 cluster ranges and row-local 26.6 placement. The optional shaped renderer and SHM pipeline consume that contract. The native Wayland application is not yet wired to it.

## Candidate comparison

| Candidate | Strengths | Terminal-specific concerns | Current assessment |
|---|---|---|---|
| HarfRust + Skrifa + Swash + font discovery adapter | Low-level OpenType shaping; shared read-fonts ecosystem; Swash handles scalable outlines and embedded Apple/Google/Microsoft color bitmap and COLR/CPAL glyph sources; Skrifa exposes COLRv0/v1 paint traversal | Aurea must own font matching/fallback, bidi itemization, cache policy, scale conversion and grid mapping; COLRv1 gradient/transform compositing requires a verified paint-sink path rather than assuming Swash alone covers every v1 paint graph | **Preferred architecture to prototype** |
| Parley / Parley Engine + Fontique | HarfRust-backed shaping; reusable font and layout contexts; lower-level Parley Engine exposes analysis, itemization, shaping and cluster data; higher-level Parley adds line breaking and bidi layout | Higher-level line layout must not override terminal rows/cell widths; current latest Parley docs report MSRV Rust 1.96; integration surface and dependency graph require review | Strong alternative, especially Parley Engine only |
| COSMIC Text | Integrated shaping, font discovery/fallback, bidi, layout and optional rasterization; mature practical integration surface | General-purpose paragraph layout is broader than the terminal needs; its abstraction would own more layout policy than Aurea wants; its association with another desktop is not itself a technical objection | Keep as a benchmark/reference, not a default dependency |
| Rustybuzz | Historically useful pure-Rust HarfBuzz port and already used by the compositor | Upstream repository is archived and explicitly recommends migration to HarfRust; do not select it for new Terminal work | Do not add as a new dependency |

## Evidence and compatibility notes

- The Rustybuzz upstream repository is archived and its README recommends HarfRust. The Aurea compositor currently pins Rustybuzz 0.14.1; that existing use is a separate migration concern and must not be changed as a side effect of Terminal work.
- HarfRust is the HarfBuzz project's Rust port. Its current upstream README describes matching HarfBuzz 15.0.0 and using the `read-fonts` parsing stack.
- Parley 0.14.0 is backed by HarfRust and provides shared `FontContext` and `LayoutContext`. Its current docs state an MSRV of Rust 1.96. Parley Engine exposes analysis, itemization, shaping and shaped-cluster data without requiring the higher-level paragraph layout API.
- COSMIC Text's current docs describe HarfRust shaping, fontdb discovery, optional Swash rasterization and bidirectional layout. This makes it technically relevant as a comparison target, but does not make the COSMIC desktop or its visual system part of AureaOS.
- The AureaOS compositor already has an independent text implementation and a dedicated FreeType color-emoji path. The Terminal backend must not silently duplicate compositor font loading or introduce incompatible font ownership. A later shared Aurea text service may consolidate these implementations, but that is a separate, explicitly scoped architecture block.

## Proposed prototype composition

Prototype the smallest low-level composition that can satisfy the existing `TextShaper` contract:

1. **Shaping:** HarfRust, hidden behind a private Aurea adapter.
2. **Font parsing and metrics:** Skrifa/read-fonts, subject to version and license verification.
3. **Glyph rasterization:** Swash for outlines and its documented color glyph sources (Apple sbix, Google CBLC/CBDT and Microsoft COLR/CPAL); validate exact COLR version behavior against the pinned release. Skrifa's color-glyph paint API is the candidate path for COLRv1 paint graphs that require gradient/transform traversal not emitted by Swash.
4. **Font discovery and fallback:** evaluate Fontique against a small Aurea-owned font catalog/selector. Do not assume a system font scan is appropriate for the Live image.
5. **Bidirectional analysis:** explicit paragraph/run analysis before shaping; the terminal's row boundaries and cell mapping remain authoritative.
6. **Caching:** Aurea-owned bounded face, shape and raster caches. No per-cell font-system construction and no unbounded global cache.
7. **Adapter:** map backend glyph IDs, cluster byte ranges, advances, offsets, bearings and pixel formats into `ShapedTextRun`; reject malformed or out-of-range results before composition.

This is a prototype direction, not a dependency commitment. Swash's upstream feature list documents Apple sbix, Google CBLC/CBDT and Microsoft COLR/CPAL color sources, while Skrifa documents COLRv0/v1 traversal and raw embedded bitmap access. These capabilities are not interchangeable: verify whether the exact Swash version fully paints the COLR/CPAL version in each Aurea font. If COLRv1 gradients, transforms or composites are not fully handled by Swash, use Skrifa's ColorPainter/paint graph with an Aurea-owned bounded raster canvas. Do not silently flatten unsupported paint nodes or convert full-color glyphs to monochrome. Test Noto Color Emoji assets actually shipped by AureaOS, including ZWJ families, flags, variation selectors and skin-tone modifiers. Unsupported formats must fail safely to a documented fallback, never panic or corrupt the frame.

## Acceptance gates

Before selecting or wiring a production backend, demonstrate:

- Latin shaping, kerning and combining marks across cell boundaries.
- CJK wide cells and terminal-cell advance preservation.
- Arabic/Hebrew bidi itemization and visual run order without changing terminal row ownership.
- Emoji ZWJ sequences, flags, keycaps, variation selectors and skin-tone modifiers as complete clusters.
- Color glyph rasterization with correct alpha semantics and no monochrome conversion.
- Deterministic font fallback using the AureaOS font set.
- Malformed font and missing glyph behavior without panic, crash, unbounded allocation or Wayland-loop blocking.
- Bounded reusable caches, explicit worker ownership and cancellation behavior.
- Compatibility with the repository's actual Rust toolchain, Fedora 45 build environment and licenses of the complete transitive dependency tree. The workspace currently uses edition 2024 and CI installs stable Rust but does not declare a project MSRV; pinning an MSRV is a prerequisite before accepting a new font stack.

## Implementation constraints

- Do not add a font-engine dependency to the workspace until the prototype and compatibility gates are reviewed.
- Do not replace the compositor's Rustybuzz dependency during this Terminal block.
- Do not introduce GTK, Qt, another desktop toolkit, or another compositor's UI framework.
- Keep third-party types private to the backend adapter; public Aurea APIs remain backend-neutral.
- Keep the existing grapheme renderer temporarily for migration only. The native application must switch to the shaped path only after the backend, frame lifecycle and failure handling are integrated.
- Do not run repeated build/test cycles while this block is being assembled. Perform one deliberate integrated verification pass when the backend and native frame path are complete.

## Decision

**Proceed with an isolated HarfRust + Skrifa + Swash prototype, and evaluate Fontique as the font-selection layer.** Prefer Parley Engine only if the prototype demonstrates materially better bidi/itemization/fallback correctness without imposing unwanted paragraph layout or an incompatible MSRV. Keep COSMIC Text as a comparison reference, not a project identity or UI dependency.

No Cargo dependency has been added and no production backend is claimed to exist. This decision authorizes the next isolated prototype step only; final selection follows the acceptance gates above.
