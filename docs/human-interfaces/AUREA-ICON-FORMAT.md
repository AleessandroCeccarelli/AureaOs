<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Adaptive Icon Bundle (AAIB)

Version: 1

## Purpose and design boundary

AAIB is AureaOS's small, open, documented, optional metadata format for application identity artwork. It is mandatory for AureaOS first-party applications and voluntary for third-party applications. It is not a replacement for Linux image formats or Desktop Entry files. Artwork remains standard SVG; standard PNG exports may be supplied for desktop environments that do not consume SVG. AureaOS-specific metadata describes the approved Light/Dark artwork pair and the relationship between the assets.

The format deliberately keeps Linux interoperability:

- Application identity is a reverse-DNS Desktop Entry ID, for example `org.aureaos.Terminal`.
- Applications continue to publish standard `.desktop` files and set `Icon=org.aureaos.Terminal`.
- The generic fallback is installed in the Freedesktop `hicolor` icon theme using the same icon name.
- Canonical artwork is SVG; it is not wrapped in a proprietary image container.
- AAIB metadata is TOML, suitable for review, packaging and future parser implementations.
- Generated runtime textures are implementation artifacts, not canonical artwork.

AAIB is the AureaOS presentation extension layered on Linux conventions. It must not create a parallel application-launching, MIME, icon-theme or desktop-entry mechanism.

## Package layout

A registered application bundle has this logical layout:

```text
/usr/share/aureaos/human-interfaces/icons/applications/
└── org.aureaos.Terminal/
    ├── icon.toml
    ├── light.svg
    ├── dark.svg
    ├── high-contrast-light.svg       # optional
    ├── high-contrast-dark.svg        # optional
    └── generated/
        ├── light-64.rgba
        ├── light-96.rgba
        ├── light-128.rgba
        ├── light-192.rgba
        ├── dark-64.rgba
        ├── dark-96.rgba
        ├── dark-128.rgba
        └── dark-192.rgba
```

Source bundles remain in `Aurea-Design/icons/source/applications/`; generated outputs remain in `Aurea-Design/icons/generated/applications/`. The installed path is owned by the Human Interfaces package. Do not write generated assets into the source directory.

## Source manifests

Editable first-party masters remain in `Aurea-Design/icons/source/applications/`. Their source manifests use the filename `<application>.aurea-icon.toml` and reference the canonical SVG masters in that source directory. The packaging step materializes the normalized bundle layout shown above, copies the approved variants to `light.svg` and `dark.svg`, and writes a package-local `icon.toml` whose paths remain inside the installed bundle.

The first source-manifest example is `Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml`. It registers `org.aureaos.Terminal`, the 64-logical-pixel reference canvas, the two transparent prompt-glyph variants and the approved export sizes. It is the reference implementation for future first-party manifests; it does not imply that other applications already have reviewed Dark artwork.

## Manifest: `icon.toml`

The manifest uses UTF-8 TOML and this versioned schema:

```toml
format = "aurea-icon"
version = 1
desktop_id = "org.aureaos.Terminal"
display_name = "Aurea Terminal"
logical_size = 64
view_box = "0 0 1024 1024"

[artwork]
kind = "application-symbol"
symbol_only = true
transparent_canvas = true
preserve_alpha = true
container = "none"
preserve_brand_colors = true

[variants]
light = "light.svg"
dark = "dark.svg"
high_contrast_light = "high-contrast-light.svg"
high_contrast_dark = "high-contrast-dark.svg"

[export]
source_format = "svg"
runtime_format = "rgba8-premultiplied"
pixel_sizes = [64, 96, 128, 192]
```

The two high-contrast fields are optional and must be omitted when no approved artwork exists. Light and Dark are mandatory for a complete AAIB application bundle. Paths are relative to the bundle directory, must remain inside that directory, and must not be URLs or absolute paths. The loader must reject path traversal, unsupported versions, missing mandatory variants, malformed dimensions and invalid asset keys.


## Source validation / Validazione delle sorgenti

### English

Before an AAIB source manifest is accepted for packaging, validate it from the repository root:

```bash
python3 tools/assets/validate_aurea_icons.py
```

To validate selected manifests only:

```bash
python3 tools/assets/validate_aurea_icons.py Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml
```

The validator uses Python 3.11+ standard-library modules only. It checks the AAIB format/version, Desktop Entry ID, mandatory transparent symbol-only artwork policy, Light/Dark SVG presence, source-path containment, SVG root and viewBox, forbidden active/external SVG content, export formats and raster-size declarations. It reports each manifest independently and exits non-zero if any manifest is invalid. It does not render artwork, prove visual quality, verify licensing, create packages or claim runtime integration.

### Italiano

Prima di accettare un manifesto AAIB per il confezionamento, eseguire la validazione dalla radice del repository:

```bash
python3 tools/assets/validate_aurea_icons.py
```

Per controllare soltanto alcuni manifesti:

```bash
python3 tools/assets/validate_aurea_icons.py Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml
```

Il validatore utilizza esclusivamente moduli della libreria standard di Python 3.11 o successivo. Controlla formato e versione AAIB, identificativo Desktop Entry, requisiti obbligatori di simbolo trasparente senza contenitore, presenza delle varianti SVG chiara/scura, confinamento dei percorsi, elemento radice e viewBox SVG, contenuti SVG attivi o riferimenti esterni vietati, formati di esportazione e dimensioni raster dichiarate. Analizza ogni manifesto separatamente e restituisce un codice di errore se almeno uno non è valido. Non esegue il rendering, non certifica la qualità visiva, non verifica le licenze, non crea pacchetti e non dimostra l'integrazione a runtime.


## Bundle generation / Generazione dei bundle

### English

After source validation, generate normalized application bundles from the repository root:

```bash
python3 tools/assets/build_aurea_icon_bundles.py
```

The generator discovers every `*.aurea-icon.toml` manifest under `Aurea-Design/icons/source/applications/`. To build one application only:

```bash
python3 tools/assets/build_aurea_icon_bundles.py Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml
```

To select another destination:

```bash
python3 tools/assets/build_aurea_icon_bundles.py --output-root /path/to/aaib-output
```

Each manifest produces one directory named by its Desktop Entry ID. The generator copies the canonical Light and Dark SVG masters into that directory as `light.svg` and `dark.svg`, and writes a normalized package-local `icon.toml`. It never edits source artwork. Publication uses a temporary directory on the destination filesystem and an atomic rename, so consumers do not see a half-written bundle. Existing bundle directories are never overwritten: move the old output aside before regenerating it.

This first generator deliberately packages canonical SVG plus metadata only. It does not rasterize RGBA textures, install files into the host, create RPMs, write the Freedesktop `hicolor` fallback, or wire the compositor/provider. Those are separate pipeline stages and must not be inferred from a successful bundle generation.

The Fedora Live image pipeline validates the Aurea Terminal source manifest, generates its normalized AAIB bundle in a temporary build directory and installs the three canonical runtime files under `/usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal/`. It separately publishes the Light artwork as `hicolor/scalable/apps/org.aureaos.Terminal.svg` and a 256×256 PNG fallback. The ISO validator checks both publication paths and both AAIB appearance variants. This makes the bundle available to the Human Interfaces loader; it does not, by itself, prove that the compositor or cross-process desktop service consumes the registry at runtime. Other first-party applications will be added to this pipeline when their reviewed Light/Dark artwork and source manifests exist.

### Italiano

Dopo la validazione delle sorgenti, generare i bundle applicativi normalizzati dalla radice del repository:

```bash
python3 tools/assets/build_aurea_icon_bundles.py
```

Il generatore individua tutti i manifesti `*.aurea-icon.toml` in `Aurea-Design/icons/source/applications/`. Per generare un solo bundle:

```bash
python3 tools/assets/build_aurea_icon_bundles.py Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml
```

Per scegliere una destinazione diversa:

```bash
python3 tools/assets/build_aurea_icon_bundles.py --output-root /percorso/aaib-output
```

Ogni manifesto produce una directory denominata con il Desktop Entry ID dell'applicazione. Il generatore copia i master SVG chiaro e scuro nella directory come `light.svg` e `dark.svg`, quindi crea un `icon.toml` normalizzato per il pacchetto. Non modifica mai le opere sorgenti. La pubblicazione avviene tramite una directory temporanea sullo stesso filesystem e una rinomina atomica: i componenti che leggono il bundle non possono vedere un pacchetto scritto solo parzialmente. Le directory già esistenti non vengono sovrascritte: spostare il vecchio output prima di rigenerarlo.

Questa prima versione genera deliberatamente soltanto SVG canonici e metadati. Non rasterizza texture RGBA, non installa file sul sistema host, non crea RPM, non scrive il fallback Freedesktop `hicolor` e non collega ancora compositor e provider. Sono fasi separate e non vanno considerate completate solo perché il bundle è stato generato.

La pipeline della Live Fedora valida il manifesto sorgente di Aurea Terminal, genera il bundle AAIB normalizzato in una directory temporanea e installa i tre file canonici in `/usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal/`. Pubblica inoltre l'opera Light nel tema `hicolor` sia in SVG scalabile sia come PNG da 256×256. Il validatore ISO controlla entrambi i percorsi di pubblicazione e le due varianti AAIB. Questo rende il bundle disponibile al loader di Human Interfaces, ma non dimostra da solo che compositor o servizio desktop tra processi consumino il registro a runtime. Le altre applicazioni proprietarie saranno aggiunte alla pipeline quando avranno opere Light/Dark revisionate e i rispettivi manifesti sorgente.

## Visual contract

- The visible artwork is only the application's authentic symbol.
- No square, rounded square, circle, badge, tile, backing plate, frame, clipping mask or system-created container is allowed.
- The SVG canvas is transparent outside the symbol. Preserve alpha during export and rendering.
- Light and Dark variants preserve the same symbol identity, silhouette, geometry, optical center and recognizable internal design.
- The variants may use different approved foreground fills, outlines or carefully adjusted internal contrast so the mark remains legible on the corresponding AureaOS surfaces. These are authored artwork variants, not a global CSS tint or an automatic color inversion.
- Do not change brand colors unless the brand owner approves the theme-specific artwork.
- High-contrast variants are separately authored and opt-in. If the active high-contrast variant is absent, do not silently recolor the mark; use the approved regular variant for that scheme and let the surrounding accessible UI provide its own focus/selection indication.
- Theme adaptation never changes the icon slot, logical size, hit target, label placement or layout.
- Dock hover, running indicators, focus rings, badges and selection are separate UI elements outside the SVG artwork.

## Appearance model inspired by macOS

AureaOS adopts Apple's system-managed appearance model, not Apple's icon geometry. macOS Tahoe supports default, dark, clear and tinted icon appearances, with layered artwork and system-selected presentation. AureaOS adapts the useful parts while preserving its own symbol-only rule: no square, rounded-square, circular backing, tile, clipping mask or enclosing shape is imported from Apple's platform convention.

AAIB therefore distinguishes the **system appearance** from the **artwork treatment**:

| System appearance | AureaOS behavior |
|---|---|
| Default / Light | Canonical full-color symbol artwork |
| Dark | Authored complementary variant, usually more subdued and tuned for dark surfaces; preserve recognizable brand colors |
| Tinted | Optional system treatment applied to the symbol's alpha silhouette using the user's selected semantic tint; never tint a backing shape |
| Clear | Optional translucent/material treatment applied to the symbol itself, not a glass tile or plate |
| Monochrome | Optional single-tone symbol for compact/monochrome surfaces; not the default Dark appearance |
| High Contrast | Explicitly authored accessible variant where available; otherwise preserve the regular scheme artwork |

Default and Dark are mandatory for applications whose original mark does not remain legible in both schemes. Tinted, Clear and Monochrome are optional presentation modes, not mandatory duplicate SVGs: Human Interfaces may derive them from a validated foreground/layer representation. A per-application authored variant takes precedence over a derived treatment.

**Dark does not mean white.** Dark variants should be based on the canonical artwork, use complementary colors from the application's identity, and avoid excessive brightness. A black symbol that disappears on a dark surface must retain its original black fill and receive only the minimum approved contour or edge treatment needed for legibility. For Aurea Terminal, the Dark variant remains black and uses a restrained white outline around the prompt chevron and command cursor; the white is an edge, never a replacement fill. Do not recolor the symbol blue/cyan, invert it, or add a backing shape. Apply this identity-first principle to every AureaOS first-party icon and to third-party icons only after explicit adoption of AAIB.

### Layered source artwork

AAIB may package a simple foreground symbol or a set of named transparent layers. Layers preserve one application identity and are not independent icons. The system may apply restrained depth, translucency or tonal treatments to the symbol layers, but may not synthesize a background tile. The first AAIB version remains compatible with a single SVG per appearance; a later manifest revision can add explicit layer groups without changing Desktop Entry IDs or application requests.

### User preference and ownership

The user chooses the AAIB icon appearance centrally in system Settings. The default policy follows the system Light/Dark appearance. Tinted, Clear and Monochrome are optional global preferences for AAIB participants; applications cannot choose a private AAIB appearance mode. Human Interfaces resolves the selected mode once and provides the same result to Launcher, Dock, desktop, task switcher, settings and application listings for participating applications. Non-participating third-party applications remain on their upstream icon assets and normal Freedesktop icon-theme behavior; the AAIB preference must not recolor or replace them.

## How to create an application icon

1. **Confirm identity.** Start from the app's approved symbol, not a generic Fluent glyph, an app tile or a screenshot of a launcher.
2. **Prepare the master.** Create a self-contained SVG with a `1024 × 1024` viewBox and transparent canvas. Remove all enclosing tile/background artwork. Keep only the actual application symbol.
3. **Create the Light variant.** Check the symbol against the canonical Light desktop, Launcher and Dock surfaces. Adjust only the artwork needed for legibility while preserving the original identity.
4. **Create the Dark variant.** Duplicate the approved geometry, then preserve the original symbol colors and geometry. If the mark needs separation from a dark surface, add a restrained outline only to its distinctive contours; do not replace its fill with white, recolor it blue/cyan, invert it, or add a background shape. For Aurea Terminal, the glyph remains black with a fine white contour.
5. **Create optional high-contrast variants.** Only when a deliberate, recognizable, approved design is available. Do not synthesize them by indiscriminate recoloring.
6. **Check optical consistency.** Compare both variants side by side. The silhouette, proportions, visible bounds, visual center and negative space must match.
7. **Write `icon.toml`.** Use the exact Desktop Entry ID and relative variant filenames. Do not put filesystem paths into the application code.
8. **Export.** Render each SVG at 64, 96, 128 and 192 pixels using the pinned host SVG renderer. Convert to the documented tightly packed premultiplied RGBA8 runtime representation. Preserve alpha; validate exact byte length and record renderer/version and source checksums in the export manifest.
9. **Install.** Package canonical SVGs and metadata below the Human Interfaces icon root. Install the selected generic fallback as `/usr/share/icons/hicolor/scalable/apps/<desktop-id>.svg`; the app's Desktop Entry uses the same `Icon=<desktop-id>`.
10. **Register and consume.** Register the Desktop Entry ID and variant asset keys with the central Human Interfaces provider. Applications request their identity by ID; they never select Light/Dark files themselves.
11. **Review.** Inspect the symbol on actual Light and Dark desktop surfaces at 1x, 1.5x, 2x and 3x. Reject any variant that is clipped, enclosed, low-contrast or visually different in identity.

## Runtime selection

The system supplies the resolved `IconAppearance` from the shared appearance service:

1. Read the active `ColorScheme` (Light or Dark), high-contrast preference and output scale.
2. Human Interfaces selects the matching registered variant. For high contrast, use an explicitly authored variant when present; otherwise retain the approved regular variant for that scheme.
3. Return an `IconDescriptor` containing a logical asset key, appearance variant, logical size, transparent-artwork treatment and `container = none`.
4. The compositor resolves the key against the installed Human Interfaces asset root, selects the raster density, and uploads/caches the RGBA texture. The renderer does not recolor, mask or frame the mark.
5. When appearance changes, invalidate only the affected cache entry and request the matching variant. Keep the same logical layout geometry.

Human Interfaces is the sole registry, selector and packaging authority for AAIB participants. The compositor is a consumer/renderer. Applications are clients of the Desktop API. No application may implement its own competing icon resolver.


## Human Interfaces bundle loading / Caricamento bundle in Human Interfaces

### English

The Rust runtime loader lives in `components/aurea-human-interfaces/src/icon_bundle_loader.rs`. It reads normalized package bundles and registers their Light/Dark asset keys in the shared `ApplicationIconRegistry`.

- Use `load_application_icon_bundles(path)` when the desktop composition root supplies an explicit bundle root.
- Use `load_system_application_icon_bundles()` for the standard installed root: `/usr/share/aureaos/human-interfaces/icons/applications`.
- The loader accepts only direct child bundle directories with a matching Desktop Entry ID, AAIB version 1 metadata, symbol-only transparent artwork, and regular local `light.svg` / `dark.svg` files.
- Symlinked bundle directories are ignored. Variant files must be regular files; path traversal and non-normalized filenames are rejected.
- A malformed bundle or duplicate application ID fails the load with a typed error. It is not silently replaced by a fallback or partially registered.
- The registry returns logical keys such as `org.aureaos.Terminal/light.svg`; it does not expose filesystem paths or decode SVG.

This is now a real in-process bundle-to-registry path. It does not yet make the compositor consume the provider, provide D-Bus transport, decode SVG, create GPU textures, or implement Tinted/Clear/Monochrome rendering. Those remain separate integration tasks.

### Italiano

Il caricatore Rust a runtime si trova in `components/aurea-human-interfaces/src/icon_bundle_loader.rs`. Legge i bundle normalizzati e registra le chiavi delle varianti chiare e scure nel registro condiviso `ApplicationIconRegistry`.

- Usare `load_application_icon_bundles(path)` quando il composition root del desktop fornisce esplicitamente la directory dei bundle.
- Usare `load_system_application_icon_bundles()` per la directory standard installata: `/usr/share/aureaos/human-interfaces/icons/applications`.
- Il caricatore accetta soltanto directory bundle figlie dirette, con Desktop Entry ID corrispondente, metadati AAIB versione 1, simbolo trasparente senza contenitore e file locali regolari `light.svg` / `dark.svg`.
- Le directory bundle che sono collegamenti simbolici vengono ignorate. Le varianti devono essere file regolari; attraversamenti di percorso e nomi non normalizzati vengono rifiutati.
- Un bundle non valido o un ID applicazione duplicato interrompe il caricamento con un errore tipizzato. Non viene sostituito silenziosamente da un fallback e non viene registrato parzialmente.
- Il registro restituisce chiavi logiche come `org.aureaos.Terminal/light.svg`: non espone percorsi del filesystem e non decodifica SVG.

Ora esiste un vero percorso in-process dal bundle al registro. Questo non significa ancora che il compositor utilizzi il provider, che esista il trasporto D-Bus, che gli SVG vengano decodificati, che siano create texture GPU o che siano implementati i rendering Tinted/Clear/Monochrome. Queste attività restano integrazioni distinte.

## Application integration

A native AureaOS application publishes a normal Desktop Entry:

```ini
[Desktop Entry]
Type=Application
Name=Aurea Terminal
Exec=aurea-terminal
Icon=org.aureaos.Terminal
Categories=System;TerminalEmulator;
```

Its UI asks the shared Desktop API for `ApplicationIconId("org.aureaos.Terminal")`. It does not open SVG/PNG/RGBA files directly, hard-code a theme branch or bundle another copy of the mark. The system appearance service supplies Light/Dark state; Human Interfaces resolves the variant centrally.

The current `IconProvider` and `ApplicationIconRegistry` are in-process contracts. They do not yet constitute a cross-process D-Bus service. Cross-process transport must be added at the desktop-service boundary without changing AAIB, the Desktop Entry ID or the application-facing semantic request.


## Optional authoring utility / Strumento facoltativo di creazione

### English

`tools/aurea-image/` contains Aurea Image, a standalone Linux desktop utility for preparing AAIB bundles. It is intentionally outside the Cargo workspace and is not installed in the base ISO. It imports developer-prepared Light and Dark SVG masters, validates their basic structure and creates a new normalized AAIB bundle. It never edits installed applications or upstream artwork.

Aurea Image is an initial bundle-authoring utility, not yet a full raster/vector graphics editor: it does not remove backgrounds, draw or trace symbols, invent a Dark variant, or perform automatic brand recoloring. Those capabilities may be considered as separate, explicit editing operations in future versions.

### Italiano

`tools/aurea-image/` contiene Aurea Image, un'applicazione Linux autonoma per preparare bundle AAIB. È intenzionalmente fuori dal workspace Cargo e non viene installata nella ISO base. Importa master SVG chiaro e scuro preparati dallo sviluppatore, ne verifica la struttura essenziale e crea un nuovo bundle AAIB normalizzato. Non modifica mai applicazioni installate né opere upstream.

Aurea Image è inizialmente uno strumento per creare bundle, non ancora un editor grafico raster/vettoriale completo: non rimuove sfondi, non disegna o vettorializza simboli, non inventa la variante scura e non ricolora automaticamente i marchi. Queste funzioni potranno essere valutate in futuro come operazioni di modifica separate ed esplicite.

## Linux compatibility and naming

- Use reverse-DNS IDs for application identity and the exact same ID for the Desktop Entry filename, `Icon=` value and AAIB manifest.
- Keep standard icon-theme fallback assets under the Freedesktop `hicolor` hierarchy.
- Use SVG for scalable masters and PNG only where a target requires a raster fallback.
- Use XDG data locations and package ownership; never rely on a repository-relative path at runtime.
- Do not redefine `.desktop`, `index.theme`, MIME types, icon-theme lookup or standard Linux file naming.
- AAIB is metadata plus theme-specific artwork, not a new binary image codec.

## Current implementation boundary

The Desktop API exposes an explicit selected Light/Dark/high-contrast asset variant. Human Interfaces contains a thread-safe in-process application-icon registry. The macOS-inspired Default/Dark/Tinted/Clear/Monochrome appearance policy is now a design contract; Tinted/Clear/Monochrome derivation and the central Settings control still need implementation. Existing Fluent glyph name mapping remains a separate symbol family.

The compositor still contains legacy/local asset mapping in `Aurea-Platform/aurea-compositor/src/desktop/icon_assets.rs`; it must be migrated to consume resolved descriptors before the central provider is the only runtime path. Existing first-party SVG masters also need individual Dark variants and per-app manifests before their bundles can be considered complete. The Aurea Terminal Dark symbol is the first paired variant: black glyph with a restrained white contour, not a white or blue/cyan glyph; the remaining app artwork must be reviewed and authored, not blindly recolored.

This document specifies the format and integration contract. It does not claim the full compositor migration, manifest parser, packaging generator, D-Bus transport or all application variants are already complete.
