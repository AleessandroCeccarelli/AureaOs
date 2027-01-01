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
│   └── raster.rs
├── text_face.rs
└── text_face/
    └── manager.rs
```

## Ownership

| Module | Single responsibility |
| --- | --- |
| `text.rs` | Declares the text-engine modules and exports the public face type. |
| `text/manager.rs` | Coordinates one face, its size/scale, measurements, fitting and draw lifecycle. |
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

The text engine has been split into the modules above. Text fitting now uses
extended grapheme boundaries so truncation does not cut apart combining,
modifier, flag, keycap or ZWJ sequences.

The following work remains in this block:

1. Add a dedicated whole-grapheme face resolver adapter over the shared
   `FontCoverageProvider` contract.
2. Group adjacent graphemes by resolved face before shaping, so contextual
   shaping is retained within each same-face run.
3. Apply Unicode VS15/VS16 and default emoji presentation to the resolver.
4. Keep color glyph source selection and alpha/premultiplication behavior
   explicit and verified.
5. Connect the shared text engine to compositor, shell, panel preview and
   application drawing paths without private font inventories.
6. Extend the font catalog client/service boundary so selected user fonts are
   available without leaking filesystem paths or importing RPM-owned fonts.

No test, build, formatting, ISO generation or validation campaign is performed
as part of this implementation sequence. Those activities remain deferred
until the complete Fonts & Emoji block is ready and explicitly authorized.
