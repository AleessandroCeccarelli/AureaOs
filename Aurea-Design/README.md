<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Human Interfaces

The single design authority for AureaOS visual identity, desktop interaction, shared interface rules and reusable human-facing assets.

## Product direction

**Windows 11 aesthetics; macOS-level coherence; AureaOS identity throughout.**

Windows 11 is the primary reference for AureaOS aesthetics: neutral light/dark palettes, familiar blue accents, gradients, layered soft shadows, rounded geometry, subtle borders, translucent Mica/Acrylic-like materials, restrained blur and saturation, Fluent-inspired controls and short polished transitions. These define how AureaOS looks.

macOS is the primary reference for system-wide coherence and integration. AureaOS must behave as one carefully composed product: shared components, consistent application chrome, common interaction states, predictable menus and commands, coordinated notifications, centralized preferences, deep system/application integration and consistent behavior across every first-party app. This defines how every part belongs together. Coherence is an architectural requirement, not merely a visual resemblance or a notification preference.

- **Windows 11** defines the aesthetic direction: colors, tonal hierarchy, gradients, shadows, elevation, materials, Fluent-inspired controls and visual effects.
- **macOS** defines the coherence benchmark: one design system, shared capabilities, common components, consistent behavior and seamless application-to-system integration.
- **KDE Plasma** may inform selected functional choices such as the floating bottom dock, adaptable panel behavior and workspace flexibility; it does not define a competing visual language.

AureaOS must not copy proprietary Windows/macOS artwork, logos, product names or exact branded assets. It translates these principles into original AureaOS components, symbols, typography and Italian identity. The canonical tokens in design-system/tokens/index.css govern the actual values.

## Design authority

The following hierarchy prevents competing specifications:

1. `design-system/tokens/index.css` is the sole canonical CSS token source.
2. [Desktop Experience](DESKTOP-EXPERIENCE-SPEC.md) defines the overall shell experience and desktop behavior.
3. [Application Design Guidelines](APP-DESIGN-GUIDELINES.md) defines shared first-party application conventions.
4. `design-system/components/` defines reusable component contracts.
5. `design-system/patterns/` defines recurring compositions and workflows.
6. [Keyboard and Command Conventions](design-system/KEYBOARD-AND-COMMAND-CONVENTIONS.md) owns shortcut defaults, ownership and command consistency.
7. Collection READMEs define asset-specific formats, provenance, licensing and integration status.

If two documents appear to conflict, preserve the hierarchy above and update the lower-level document rather than creating a second design rule.

## Asset governance

[Asset Register](ASSET-REGISTER.md) is the collection-level index for source assets, upstream material, licenses, provenance gaps, generated outputs and runtime ownership. It distinguishes documented inventory from technical or visual validation; consult the owning collection README and retained upstream notices for authoritative detail.

## Repository ownership

This directory is the canonical home for Human Interfaces design specifications, editable visual masters, third-party reference assets and generated design resources. The native Rust crate remains separate at `components/aurea-human-interfaces/`; it consumes the shared assets and exposes native contracts. Keep source artwork and product specifications here, and keep Rust implementation code in the crate.

## Directory map

| Directory | Responsibility |
|---|---|
| `brand/` | AureaOS identity references, future canonical logo masters and presentation artwork |
| `design-system/` | Canonical tokens, component contracts, patterns and keyboard conventions |
| `icons/` | Original application, system, launcher and folder artwork |
| `symbols/` | Curated third-party symbol sources and AureaOS semantic catalog |
| `cursors/` | Original pointer artwork and generated Xcursor themes |
| `fonts/` | Font sources, notices and typography decisions |
| `themes/` | Compatibility entry points delegating to canonical tokens |
| `resources/` | Wallpapers, illustrations, textures and sound-theme assets |
| `components/` | Focused visual examples of shared components |
| `prototypes/` | Desktop and application design experiments |
| `previews/` | Review exports for components, fonts, icons and themes |

There is no parallel `assets/` directory: reusable assets have one canonical home.

## Current asset inventory

- **Application icons:** canonical transparent-symbol SVG masters exist for Quaero, Fides, Aurea Wallet, Aurea Store, Aurea Time and Aurea Terminal. Legacy complete-tile variants are deprecated and excluded from new UI/runtime use.
- **Launcher identity:** the approved launcher identity is a standalone transparent symbol under `icons/source/system/`; any legacy tile variant is deprecated.
- **Iconography rule:** every application icon is only the application's own symbol. No square, circle, rounded-square, tile, frame, plate, mask or decorative background is permitted.
- **Folder artwork:** Fides folder family v5 provides 14 semantic locations, light/dark variants and open/drop states.
- **System symbols:** the retained Fluent UI subset contains 90 concepts and 180 SVG source files; the native semantic mapping currently covers 89 concepts.
- **Sounds:** 16 original procedural source effects and a review preview are retained; runtime event files are a separate pending integration step.
- **Fonts:** Noto families and Source Code Pro are retained as temporary development support. The proprietary Aurea Sans project is explicitly deferred and is not a current milestone.
- **Cursors:** 26 cursor roles are retained with light and dark artwork (52 SVG source masters). The Fedora Live build generates and installs light/dark Xcursor themes; the compositor has a native named-cursor rendering path. Physical visual validation remains pending.
- **Desktop Trash:** six canonical SVG states are retained in `icons/source/system/trash/`. The Fedora Live build generates and installs 24 scale/theme/state RGBA8 textures consumed by the compositor's desktop-artwork path. Other file/folder icon kinds are not yet rendered.
- **Wallpapers and illustrations:** the current collection contains eight wallpapers and four original SVG illustrations.
- **Themes:** canonical light/dark CSS tokens and compatibility wrappers are present.

These are repository source inventories, not claims that every asset is installed, packaged, rendered by the shell or validated on hardware.

## Source-of-truth rules

1. `design-system/tokens/index.css` is the sole canonical CSS token source.
2. Specifications define intended behavior; they do not prove runtime implementation.
3. Editable masters remain in their relevant `source/` collection.
4. Generated/runtime outputs stay separate from masters.
5. Third-party source assets retain their upstream licenses and notices.
6. Never replace or silently modify a source when generating an output.
7. Every collection documents purpose, provenance, format, license and integration status.
8. Do not create duplicate assets or parallel palettes to solve a local presentation issue.
9. Add new artwork only for an identified product or system need.

## Main specifications

- [Desktop experience](DESKTOP-EXPERIENCE-SPEC.md)
- [Application design guidelines](APP-DESIGN-GUIDELINES.md)
- [Design system](design-system/README.md)
- [Keyboard and command conventions](design-system/KEYBOARD-AND-COMMAND-CONVENTIONS.md)
- [Icons](icons/README.md) · [Symbols](symbols/README.md) · [Cursors](cursors/README.md)
- [Fonts](fonts/README.md) · [Resources](resources/README.md)
- [Iconography specification](icons/ICONOGRAPHY-SPEC.md)
- [Licensing and provenance](LICENSING-AND-PROVENANCE.md)
- [Status and completion roadmap](AUDIT-AND-COMPLETION-ROADMAP.md)

## Licensing

Original AureaOS material is GPL-3.0-or-later unless a file-specific notice says otherwise. Third-party material is not relicensed by the project. See [Licensing and Provenance](LICENSING-AND-PROVENANCE.md), repository `LICENSE` and `licenses/THIRD_PARTY_NOTICES.md`.

## Status boundary

Human Interfaces contains design specifications, source artwork, CSS tokens, prototypes and third-party reference assets. Some asset pipelines are integrated into the Fedora Live build and consumed by the compositor; this does not prove that the resulting desktop has been booted or visually validated on physical hardware. Never report a source asset or prototype alone as a working runtime feature.
