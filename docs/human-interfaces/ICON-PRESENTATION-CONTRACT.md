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

Application identity artwork is always transparent symbol-only artwork. No square, circle, rounded square, tile, badge-shaped backing, frame, plate, clipping mask, automatic background or other system-imposed container is permitted. Preserve the source symbol's silhouette, geometry and alpha channel. Each application supplies separately authored Light and Dark variants when needed for legibility; only approved artwork differences are allowed, never automatic inversion or global tint. Brand colors remain unchanged unless an approved theme-specific design explicitly adjusts them. This applies equally to third-party application marks and all AureaOS applications.

Examples: Firefox is its fox mark alone; Thunderbird is its bird mark alone. Quaero, Fides, Aurea Wallet, Aurea Store, Aurea Time, Aurea Terminal and every future AureaOS application follow exactly the same rule with their own authentic symbol.

## Ownership

- **Desktop API** defines technology-independent requests, appearance context and resolved descriptors.
- **Human Interfaces** is the single authority for application-icon registration, semantic symbol lookup, asset variants, theme-aware presentation policy, scale selection, packaging, caching and fallbacks. The initial Rust registry is in-process; cross-process transport remains a desktop-service responsibility.
- **Design assets** retain canonical editable SVG masters, provenance and licenses.
- **Shell and compositor** render the descriptor they receive. They must not wrap, recolor, crop, mask or otherwise reinterpret application identity artwork.
- **Applications** request a registered identity or semantic symbol. They must not copy shared assets into private resource directories or create parallel icon themes.

The API contract is in `aurea_desktop_api::icons`. Its `IconProvider` resolves an `IconRequest` against an `IconAppearance` and requested logical size, returning an `IconDescriptor` with an explicit Light, Dark or high-contrast appearance variant. `components/aurea-human-interfaces/src/application_icons.rs` provides the thread-safe in-process registry. The descriptor explicitly requires no container and alpha preservation for application identity marks. The versioned metadata and package layout are defined by [Aurea Adaptive Icon Bundle (AAIB)](AUREA-ICON-FORMAT.md).


## Runtime bundle ownership / Proprietà del caricamento runtime

### English

Human Interfaces now provides an AAIB bundle loader alongside the in-process registry. The desktop composition root chooses the explicit bundle root or calls the standard system loader. Applications and rendering surfaces must continue to request semantic application IDs; they must never construct package paths or read bundle files independently.

The loader validates package identity and required artwork metadata before registration, rejects duplicate IDs and unsafe variant paths, and returns logical asset keys. It is not a renderer and does not imply compositor or cross-process integration.

### Italiano

Human Interfaces mette ora a disposizione un caricatore dei bundle AAIB, oltre al registro in-process. Il composition root del desktop sceglie la directory esplicita dei bundle oppure richiama il caricatore standard di sistema. Le applicazioni e le superfici di rendering continuano a richiedere identificativi semantici: non devono costruire percorsi dei pacchetti né leggere autonomamente i file dei bundle.

Il caricatore verifica l'identità del pacchetto e i metadati obbligatori delle opere prima della registrazione, rifiuta ID duplicati e percorsi delle varianti non sicuri e restituisce chiavi logiche. Non è un renderer e non implica che l'integrazione con il compositor o tra processi sia già completata.

## Theme integration

The shared theme governs icon presentation consistently with AureaOS's visual language. The system-wide `IconPresentationMode` is carried in the Desktop API descriptor; applications cannot select a private mode:

- Application marks use the approved Light or Dark SVG variant selected centrally from the system appearance. Both variants preserve the same authentic symbol, silhouette, geometry, optical bounds and transparency. Dark artwork preserves the application's original symbol colors. If a black mark needs separation on a dark surface, use only a restrained contour on its distinctive edges; do not turn the symbol white, blue/cyan, or invert it. Aurea Terminal is the reference: black chevron and cursor with a fine white contour, transparent canvas. Theme adaptation must never invent a backing shape.
- Functional interface symbols use the shared semantic symbol catalog and centrally selected Regular/Filled/High Contrast variants.
- Logical size and raster density are resolved centrally from the target surface and output scale. Density must not alter layout size.
- High-contrast preferences select separately approved accessible artwork when present. If absent, the regular variant for the active scheme remains in use; the system must not silently distort application identity.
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

The Desktop API now exposes the selected appearance variant, and Human Interfaces contains a thread-safe in-process application icon registry plus a TOML-based AAIB package loader. The Aurea Terminal has the first paired transparent Light/Dark SVG sources and an AAIB source manifest; its build export and Fedora staging produce both theme variants. The compositor's existing Terminal descriptor has been updated to choose the matching filename. However, the compositor still has legacy local asset mappings for other icon families; a complete AAIB manifest loader, package generator, central provider wiring and cross-process desktop-service transport remain outstanding. The other first-party application marks still need individually authored and reviewed Dark variants and manifests. This is a staged implementation, not a claim that every app or surface already consumes the new provider.

## Acceptance

- [ ] Every application identity is rendered as its authentic standalone symbol on transparency.
- [ ] No system surface adds a geometric backing, tile, frame, mask or container.
- [ ] Launcher, Dock, desktop, task switcher and settings resolve the same registered identity.
- [ ] Human Interfaces is the sole asset/variant/scale/fallback authority.
- [ ] Light/Dark changes select approved matching application artwork and update functional glyph variants coherently.
- [ ] High contrast and output scaling are resolved centrally.
- [ ] Applications do not bundle private copies of shared AureaOS icons.
- [ ] Renderer output preserves source alpha and does not tint identity artwork.
- [ ] Runtime integration is verified separately from API and design documentation.
