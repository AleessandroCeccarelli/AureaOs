<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Integration

## Purpose

Describe the current and intended integration of semantic symbols in AureaOS applications. The semantic Rust catalog and verified source mappings are implemented in `components/aurea-human-interfaces/src/symbols.rs`. The compositor also has an internal descriptor for resolving retained Fluent assets to generated RGBA8 textures. These are separate layers; neither currently constitutes a public, application-wide symbol service.

## Intended request model

Applications should request verified AureaOS semantic names rather than upstream Fluent filenames or source paths. Names such as `folder`, `document-open`, `settings`, `network-wireless` and `window-close` are examples only until their mappings are verified.

## Mapping requirements

Each verified mapping records:
- stable AureaOS semantic name;
- exact upstream asset filename and source path, if third-party;
- verified variant;
- source dimensions/metadata where relevant;
- license/provenance reference.

Never infer a mapping from a similar-looking filename. If no retained source is suitable, create original AureaOS artwork or explicitly defer the symbol.

## Variants and sizing

Regular/Filled variants and source sizes must be verified per asset. The compositor's current internal resolver selects a generated 24, 36, 48 or 72 px texture from the requested output scale. The semantic catalog does not yet define a public fallback policy when a requested variant or mapping is unavailable. Do not silently substitute a visually different concept.

## Current implementation

The current implementation has three distinct parts:

1. **Semantic source catalog:** `aurea-human-interfaces` exposes `SymbolName`, `SymbolVariant` and exact retained SVG source mappings. The catalog currently covers 89 of the 90 retained concepts.
2. **Build-time asset generation:** `tools/assets/render-fluent-symbols.sh` converts the curated SVG source set into premultiplied RGBA8 textures for light/dark themes and 24, 36, 48 and 72 px sizes. SVG parsing is not required at runtime.
3. **Compositor-internal resolution:** `Aurea-Platform/aurea-compositor/src/desktop/icon_assets/controls.rs` resolves a semantic symbol, variant, theme and output scale to a generated asset descriptor. The compositor's icon asset layer consumes these descriptors.

The generated assets being present in the Live image proves packaging, not that every symbol is currently displayed by a UI surface. The internal compositor resolver is not a public application API, and third-party applications must not construct generated paths or depend on Fluent filenames.

## Remaining integration work

- Expose a stable symbol request contract through the shared AureaOS Human Interfaces/Desktop API boundary.
- Keep upstream paths and generated filesystem paths private to the platform.
- Define explicit behavior for unavailable mappings and variants.
- Define logical sizing and scale selection consistently across shell and applications.
- Provide a supported loading/consumption path to first-party applications and document the contract for third-party applications.
- Add end-to-end coverage proving that representative semantic requests resolve to the correct installed texture in both themes and across supported output scales.

The shared interface should remain renderer-independent. The compositor may retain responsibility for texture creation and GPU upload, while applications request semantic symbols without knowing the rendering backend.

## Runtime direction

The source collection remains curated. Expansion is driven by actual shell and application requirements, not a goal to mirror the entire upstream pack. Preserve the upstream MIT license and provenance; these remain Microsoft Fluent UI assets, not original AureaOS artwork.
