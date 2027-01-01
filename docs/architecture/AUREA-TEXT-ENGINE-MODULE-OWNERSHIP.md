<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Text Engine Module Ownership

## Purpose

This document defines the internal boundaries of the shared UI Paint text
engine. The text engine is responsible for shaping, measuring, fitting and
rasterizing text onto an AureaOS canvas. It is not a font inventory authority:
font provenance and catalog ownership remain with `aurea-font-services`.

## Module layout

The shared font authority is also split by responsibility:

```text
Aurea-APIs/aurea-font-services/src/
├── catalog.rs
├── catalog/
│   ├── manager.rs
│   ├── loader.rs
│   ├── builder.rs
│   └── source.rs
├── face.rs
├── face/
│   ├── identity.rs
│   ├── variation.rs
│   └── metadata.rs
├── fallback.rs
├── fallback/
│   ├── request.rs
│   └── coverage.rs
├── catalog_store.rs
├── face_cache.rs
├── refresh_coordinator.rs
├── manifest.rs
├── open_type.rs
└── error.rs
```

The catalog manager coordinates immutable snapshots. Loading, source admission
and bounded building have separate modules. Face identity is kept apart from
OpenType variation metadata and immutable face payloads. Fallback requests are
kept apart from the backend-neutral coverage contract.

```text
Aurea-APIs/aurea-ui-paint/src/
├── text.rs
├── text/
│   ├── manager.rs
│   ├── shaping.rs
│   ├── metrics.rs
│   ├── glyph.rs
│   ├── cache.rs
│   ├── raster.rs
│   └── run/
│       ├── manager.rs
│       ├── resolver.rs
│       ├── coverage.rs
│       └── segment.rs
├── text_face.rs
└── text_face/
    └── manager.rs
```

## Ownership

| Module | Single responsibility |
| --- | --- |
| `text.rs` | Declares the text-engine modules and exports `TextFace` and `TextRunManager`. |
| `text/manager.rs` | Coordinates one face, its size/scale, measurements, fitting and draw lifecycle. |
| `text/run/manager.rs` | Coordinates per-face renderers for complete text runs using one catalog snapshot. |
| `text/run/resolver.rs` | Resolves every extended grapheme through the shared catalog and emoji presentation classifier. |
| `text/run/coverage.rs` | Implements shaping-aware coverage using HarfRust and rejects `.notdef` output. |
| `text/run/segment.rs` | Groups adjacent graphemes with the same resolved face before shaping. |
| `text/shaping.rs` | Converts a text run into positioned glyph records using HarfRust. |
| `text/metrics.rs` | Reads typographic ascent and line-height metrics through Skrifa. |
| `text/glyph.rs` | Defines the renderer-neutral in-memory glyph image record. |
| `text/cache.rs` | Owns bounded per-face glyph results and the Swash scale context. |
| `text/raster.rs` | Rasterizes outlines/color sources and blends glyph images onto Canvas. |
| `text_face.rs` | Declares the curated font-source manager module. |
| `text_face/manager.rs` | Loads and selects faces only from the AureaOS curated font catalog. |

A new responsibility must receive its own descriptive file under its owning
folder. The manager coordinates; it must not absorb the implementation of
shaping, metrics, cache policy, rasterization or font provenance.

## Resource boundary

- `aurea-font-services` owns the catalog, stable face identities, provenance,
  user-font admission policy and complete-grapheme fallback contracts.
- UI Paint consumes immutable face bytes supplied by the curated catalog.
- UI Paint does not scan Fedora font directories or use Fedora font payloads.
- Shaping and rasterization libraries are implementation mechanisms only; they
  do not become resource providers.
- Color glyph rasterization is supported at the glyph-image layer, but this
  does not alone prove complete emoji sequence fallback or correct rendering
  in every script.

## Current implementation boundary

The text engine and shared font authority have been split into the modules
above. Text fitting uses extended grapheme boundaries. `TextRunManager`
resolves complete graphemes through the shared catalog, asks HarfRust to
verify shaped output, applies the pinned Unicode emoji-presentation
classifier, and groups adjacent clusters with the same selected face before
shaping each run. The catalog manager, bounded builder, curated loader,
source contract, face identity, face metadata and fallback contracts now
have separate files and explicit module boundaries.

The following work remains in this block:

1. Validate HarfRust whole-grapheme coverage against the complete Unicode
   sequence corpus, especially VS15/VS16, modifiers, keycaps, flags and ZWJ.
2. Add script/language-aware run segmentation and bidirectional text ordering
   without splitting grapheme clusters or losing contextual shaping.
3. Verify color bitmap pixel format, alpha premultiplication, strike selection
   and scaling against the retained AureaOS color emoji font.
4. Connect the shared text engine to compositor, shell, Terminal and all
   application drawing paths; remove their private font inventory decisions.
   Panel Preview now consumes UI Paint through an explicit RGBA8/BGRA8 adapter.
5. Extend the font catalog client/service boundary so selected user fonts are
   available without leaking filesystem paths or importing RPM-owned fonts.
6. Apply OpenType variation coordinates consistently to shaping, metrics,
   rasterization and cache identity.

Panel Preview has been migrated to the shared UI Paint run manager. Its adapter
keeps a bounded cache of size-specific managers and explicitly converts the
panel's premultiplied RGBA8 surface to and from UI Paint's premultiplied BGRA8
canvas. Aurea Terminal's proportional window-chrome typography now also uses
the shared run manager, including selected-family primary-face views and
grapheme-safe fitting. The Terminal's monospace grid renderer remains a
specialized cell-layout backend.

Focused source-level tests cover the panel channel bridge, preview drawing,
shared text fitting and selected-primary catalog behavior; they have not yet
been executed. The compositor, Shell and remaining application drawing paths
remain unmigrated. No test, build, formatting, ISO generation or validation
campaign has been run as part of this implementation sequence.
