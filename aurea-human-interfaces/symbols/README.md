<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Sources and Catalog

Separates retained third-party reference symbols from the future AureaOS semantic symbol catalog. This collection is distinct from original application identity artwork in `../icons/`.

## Structure

- `source/fluent-ui/` — curated Microsoft Fluent UI System Icons subset.
- `catalog/` — AureaOS naming, categories, source mappings and integration contract.
- `generated/` — reserved for optimized or packaged outputs.

## Current inventory

The retained subset contains 90 concepts and 180 SVG files: Regular and Filled 24 px variants where supplied. It is curated, not a mirror of the complete upstream Fluent collection.

The upstream MIT license is retained at `source/fluent-ui/LICENSE`. These remain Microsoft Fluent UI assets, not original AureaOS artwork. Preserve the upstream license and provenance; the repository GPL license does not relicense this collection.

## Catalog and runtime status

The Rust crate now exposes a verified semantic mapping for the retained 89-concept Fluent subset through `components/aurea-human-interfaces/src/symbols.rs`. The mapping API resolves Linux-friendly `SymbolName` values to exact Regular/Filled SVG source paths. It is a source catalog, not yet a runtime SVG loader or packaged asset service.

Before a mapping is approved, verify the exact retained source filename, path, variant and provenance. Do not infer a mapping from a similar-looking name. If no retained source is suitable, create original AureaOS artwork or explicitly defer the symbol.

Applications should eventually request symbols through a shared AureaOS interface using stable semantic names rather than upstream paths. Variant fallback, logical sizing, asset packaging and runtime loading remain future implementation work. Expand the mapping only after adding and verifying the corresponding Fluent source files.

Keep the source subset curated by concrete shell and application requirements; do not expand it merely to mirror the upstream collection.


Window caption controls now include semantic mappings for `window-minimize` (Fluent Subtract), `window-maximize` (Fluent Maximize), `window-restore` (Fluent Window) and `window-close` (Fluent Dismiss). The missing Subtract Regular/Filled SVG sources were added from Microsoft's Fluent UI System Icons repository and retain their upstream filenames and MIT provenance.
