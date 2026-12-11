<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Icon Presentation Contract

**Status:** System architecture contract  
**API owner:** `Aurea-APIs/aurea-desktop-api/src/icons.rs`  
**Presentation and asset owner:** `components/aurea-human-interfaces/`  
**Design authority:** `Aurea-Design/icons/ICONOGRAPHY-SPEC.md`

## Priority

Icon presentation is a first-class system and theme responsibility for AureaOS-owned applications and for third-party applications that explicitly opt in. AureaOS provides one shared icon resource and one authoritative resolution path for those participants. Third-party applications that do not opt in retain their original icon assets and the behavior expected by their developers; the desktop must display their standard Linux icon without conversion, recoloring or replacement.

The product rule is:

**Show the application's own symbol, and nothing wrapped around it.**

Application identity artwork is always transparent symbol-only artwork. No square, circle, rounded square, tile, badge-shaped backing, frame, plate, clipping mask, automatic background or other system-imposed container is permitted. Preserve the source symbol's silhouette, geometry and alpha channel. Each application supplies separately authored Light and Dark variants when needed for legibility; only approved artwork differences are allowed, never automatic inversion or global tint. Brand colors remain unchanged unless an approved theme-specific design explicitly adjusts them. This rule is mandatory for all AureaOS first-party applications. It applies to third-party applications only when their developers or maintainers explicitly adopt the AureaOS icon contract or supply compatible AAIB assets.

Examples: Firefox is its fox mark alone; Thunderbird is its bird mark alone. Quaero, Fides, Aurea Wallet, Aurea Store, Aurea Time, Aurea Terminal and every future AureaOS application follow exactly the same rule with their own authentic symbol.

## Ownership

- **Desktop API** defines technology-independent requests, appearance context and resolved descriptors.
- **Human Interfaces** is the single authority for application-icon registration, semantic symbol lookup, asset variants, theme-aware presentation policy, scale selection, packaging, caching and fallbacks. The initial Rust registry is in-process; cross-process transport remains a desktop-service responsibility.
- **Design assets** retain canonical editable SVG masters, provenance and licenses.
- **Shell and compositor** render the descriptor they receive. They must not wrap, recolor, crop, mask or otherwise reinterpret application identity artwork.
- **AureaOS first-party applications and opt-in third-party applications** request a registered identity or semantic symbol. They must not copy shared assets into private resource directories or create parallel icon themes.
- **Non-participating third-party applications** retain their upstream icon, desktop entry and standard Freedesktop/hicolor behavior. The shell/compositor uses the ordinary Linux icon lookup path for them and never rewrites their packages or assets.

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


## Third-party compatibility and opt-in / Compatibilità e adesione volontaria delle app esterne

### English

AAIB is an optional presentation contract, not a condition for installing or running software on AureaOS. No third-party package is modified, recolored, wrapped, masked or converted automatically. If an application does not provide AAIB assets and its maintainer has not opted in, AureaOS displays the icon referenced by its standard Desktop Entry using the normal Linux icon-theme lookup and Freedesktop fallback rules.

A third-party developer may opt in by shipping an AAIB bundle, by using the shared icon API where integration is available, or by explicitly preparing compatible assets with the standalone Aurea Image utility. The utility creates a new output bundle; it never edits the original application package or upstream artwork. Users must have the rights to modify and redistribute any artwork they import.

### Italiano

AAIB è un contratto di presentazione facoltativo, non una condizione per installare o utilizzare software su AureaOS. Nessun pacchetto di terze parti viene modificato, ricolorato, incorniciato, mascherato o convertito automaticamente. Se un'applicazione non fornisce risorse AAIB e il suo manutentore non ha aderito, AureaOS mostra l'icona indicata dal Desktop Entry standard, utilizzando la normale ricerca delle icone Linux e le regole di fallback Freedesktop.

Uno sviluppatore di terze parti può aderire distribuendo un bundle AAIB, utilizzando la shared icon API quando l'integrazione è disponibile oppure preparando esplicitamente risorse compatibili con l'applicazione autonoma Aurea Image. L'applicazione crea un nuovo bundle di output e non modifica mai il pacchetto originale né le opere upstream. L'utente deve possedere i diritti necessari per modificare e ridistribuire le immagini importate.
