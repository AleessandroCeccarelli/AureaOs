<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Sources and Catalog

Separates retained third-party reference symbols from the future AureaOS semantic symbol catalog. This collection is distinct from original application identity artwork in `../icons/`.

## Structure

- `source/fluent-ui/` — curated Microsoft Fluent UI System Icons subset.
- `catalog/` — AureaOS naming, categories, source mappings and integration contract.
- `generated/` — reserved for optimized or packaged outputs.

## Current inventory

The retained subset contains 94 concepts and 188 SVG files: Regular and Filled 24 px variants where supplied. The Dock status set includes Speaker 2, Speaker Mute and WiFi 2, added from the official Microsoft Fluent UI System Icons repository at revision `e4d15eae757a9b04c9b22186c0b1806f7a7134cc`. These provide volume, muted-volume and wireless-network states. The subset is curated, not a mirror of the complete upstream Fluent collection.



The Dock Bluetooth discovery state uses the dedicated `Bluetooth Searching` Fluent concept. Its 24 px Regular and Filled SVGs are retained under `source/fluent-ui/Bluetooth Searching/SVG/`, preserving the upstream filenames and MIT license. The semantic catalog exposes this as `BluetoothSearching`; the compositor preloads it alongside the ordinary Bluetooth symbol for both themes and all supported output scales.

The upstream MIT license is retained at `source/fluent-ui/LICENSE`. These remain Microsoft Fluent UI assets, not original AureaOS artwork. Preserve the upstream license and provenance; the repository GPL license does not relicense this collection.

## Catalog and runtime status

The Rust crate exposes verified semantic mappings for 92 of the 93 retained Fluent concepts through `components/aurea-human-interfaces/src/symbols.rs`. The mapping API resolves Linux-friendly `SymbolName` values to exact Regular/Filled SVG source paths. This is the semantic source catalog; it is not itself a public runtime asset service.

The build pipeline generates theme-aware RGBA8 textures, and the compositor has an internal descriptor that resolves semantic symbols to those generated assets by theme and output scale. This is compositor-internal integration, not yet a shared application-facing service. Third-party applications must not depend on upstream filenames or generated filesystem paths.

Before a mapping is approved, verify the exact retained source filename, path, variant and provenance. Do not infer a mapping from a similar-looking name. If no retained source is suitable, create original AureaOS artwork or explicitly defer the symbol.

Remaining work includes a stable shared AureaOS symbol request contract, explicit unavailable-variant behavior, common logical sizing, mapping of the one remaining retained concept, and a documented loading/consumption path for first-party and third-party applications. Expand the mapping only after adding and verifying the corresponding Fluent source files.

Keep the source subset curated by concrete shell and application requirements; do not expand it merely to mirror the upstream collection.


Window caption controls now include semantic mappings for `window-minimize` (Fluent Subtract), `window-maximize` (Fluent Maximize), `window-restore` (Fluent Window) and `window-close` (Fluent Dismiss). The missing Subtract Regular/Filled SVG sources were added from Microsoft's Fluent UI System Icons repository and retain their upstream filenames and MIT provenance.


## Generated runtime assets

The compositor consumes bounded, premultiplied RGBA8 snapshots; it does not parse SVG
at runtime. `tools/assets/render-fluent-symbols.sh` converts the retained Fluent
source subset into light/dark assets at 24, 36, 48 and 72 px. The conversion is a
build/asset-authoring step using `rsvg-convert`; no SVG interpreter or foreign
runtime bridge is added to AureaOS.

The compositor's internal asset descriptor resolves a `SymbolName`, Regular/Filled
variant, theme and output scale to the corresponding generated asset identity and
relative path. It is currently an internal compositor facility, not a shared public
application API. Applications must not construct paths or depend on Fluent filenames.
The generated files must be included by the system asset packaging step before this
descriptor can load them. Packaging and resolution do not prove that every menu or
application surface is already drawing these symbols.
