<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Icon Presentation Contract

**Status:** System architecture contract  
**API owner:** `Aurea-APIs/aurea-desktop-api/src/icons.rs`  
**Presentation and asset owner:** `components/aurea-human-interfaces/`  
**Design authority:** `Aurea-Design/icons/ICONOGRAPHY-SPEC.md`

## Priority

Icon presentation is a first-class system and theme responsibility. It is not an application-local styling choice. AureaOS provides one shared icon resource and one authoritative resolution path; desktop surfaces and applications request icons through the shared contract.

The product rule is:

**Show the application's own symbol, and nothing wrapped around it.**

Application identity artwork is always transparent symbol-only artwork. No square, circle, rounded square, tile, badge-shaped backing, frame, plate, clipping mask, automatic background or other system-imposed container is permitted. Preserve the source symbol's silhouette, original colors and alpha channel. This applies equally to third-party application marks and all AureaOS applications.

Examples: Firefox is its fox mark alone; Thunderbird is its bird mark alone. Quaero, Fides, Aurea Wallet, Aurea Store, Aurea Time, Aurea Terminal and every future AureaOS application follow exactly the same rule with their own authentic symbol.

## Ownership

- **Desktop API** defines technology-independent requests, appearance context and resolved descriptors.
- **Human Interfaces** is the single authority for application-icon registration, semantic symbol lookup, asset variants, theme-aware presentation policy, scale selection, packaging, caching and fallbacks.
- **Design assets** retain canonical editable SVG masters, provenance and licenses.
- **Shell and compositor** render the descriptor they receive. They must not wrap, recolor, crop, mask or otherwise reinterpret application identity artwork.
- **Applications** request a registered identity or semantic symbol. They must not copy shared assets into private resource directories or create parallel icon themes.

The API contract is in `aurea_desktop_api::icons`. Its `IconProvider` resolves an `IconRequest` against an `IconAppearance` and requested logical size, returning an `IconDescriptor`. The descriptor explicitly requires no container and alpha preservation for application identity marks.

## Theme integration

The shared theme governs icon presentation consistently with AureaOS's visual language:

- Application marks preserve their authentic source artwork, colors, silhouette and transparency in both Light and Dark themes. Theme adaptation must never invent a backing shape or recolor a brand mark to force contrast.
- Functional interface symbols use the shared semantic symbol catalog and centrally selected Regular/Filled/High Contrast variants.
- Logical size and raster density are resolved centrally from the target surface and output scale. Density must not alter layout size.
- High-contrast preferences may select approved accessible variants or a documented fallback; they must not silently distort application identity.
- Theme changes and output-scale changes are propagated through the shared appearance/resource lifecycle. Consumers must not independently guess variants or pixel sizes.
- Dock hover, running indicators, selection and focus feedback are separate UI elements outside the icon's transparent artwork.

Windows 11 defines the broader AureaOS aesthetic—color hierarchy, surfaces, depth and interaction states. The icon itself remains the standalone application symbol; it is not placed on a Windows-style tile or any other container.

## Runtime rules

1. Resolve icons through Human Interfaces, not by constructing source paths in clients.
2. Use the same registered application identity across Launcher, Dock, desktop, task switcher, settings and application listings.
3. Keep application marks and functional interface glyphs as separate asset families.
4. Preserve source alpha and intrinsic artwork. Do not apply a global tint to application marks.
5. Keep labels, notification badges, running indicators, selection rings and focus outlines as independent UI elements.
6. If an asset is unavailable, use a transparent, symbol-only fallback or a clear unavailable state. Never substitute a generic tile or geometric placeholder.
7. Keep third-party licensing and provenance attached to each registered source asset.
8. Do not claim runtime integration solely because a source mapping or API contract exists.

## Implementation boundary

The Desktop API contract now exists and is exported by `aurea-desktop-api`. The existing Human Interfaces semantic symbol source mapping remains a catalog-level mapping; a complete packaged runtime icon provider, asset registry and theme-aware renderer integration are still required. Until those are implemented, this document describes the mandatory contract, not a claim that every application and surface already consumes it.

## Acceptance

- [ ] Every application identity is rendered as its authentic standalone symbol on transparency.
- [ ] No system surface adds a geometric backing, tile, frame, mask or container.
- [ ] Launcher, Dock, desktop, task switcher and settings resolve the same registered identity.
- [ ] Human Interfaces is the sole asset/variant/scale/fallback authority.
- [ ] Light/Dark changes preserve application marks and update functional glyph variants coherently.
- [ ] High contrast and output scaling are resolved centrally.
- [ ] Applications do not bundle private copies of shared AureaOS icons.
- [ ] Renderer output preserves source alpha and does not tint identity artwork.
- [ ] Runtime integration is verified separately from API and design documentation.
