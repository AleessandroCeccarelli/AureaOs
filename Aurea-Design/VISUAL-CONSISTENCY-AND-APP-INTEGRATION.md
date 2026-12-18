<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Visual Consistency and Application Integration

**Status:** architecture and source audit  
**Scope:** desktop shell, compositor, first-party applications, shared APIs and compatible third-party applications.

## Product rule

**Windows 11 aesthetics. macOS coherence. AureaOS identity.**

AureaOS must look, feel and behave as one product from login to shutdown. The desktop, launcher, dock, windows, menus, dialogs, settings, notifications and every first-party application share the same visual grammar and interaction rules. Application identity comes from its purpose, content and approved iconography—not from inventing a separate palette, geometry, typography or control language.

**Windows 11 defines the aesthetics.** Translate its recognizable visual grammar into original AureaOS design: neutral Light/Dark foundations, familiar blue interactive accent, rounded geometry, restrained gradients, soft layered shadows, subtle borders, carefully controlled translucent Mica/Acrylic-like materials, Fluent-inspired controls and short polished transitions.

**macOS defines the coherence and integration benchmark.** The desktop and every first-party application must feel and behave as one product through shared components, common interaction rules, consistent application chrome, unified preferences, coordinated notifications, shared system capabilities and deep OS/application integration. Each system capability has one authoritative provider and one public contract; apps consume it rather than creating private duplicates. This is an architectural requirement, not merely a workflow or notification influence.

KDE Plasma may inform selected functional choices such as dock behavior and workspace flexibility, without introducing a competing visual language. AureaOS owns its identity, symbols, typography and implementation.

This is a product requirement, not merely a recommendation for new screens.

## Authority: one source for each responsibility

| Responsibility | Canonical owner | Must not be duplicated by |
|---|---|---|
| Visual values, semantic colors, typography/spacing/radii/materials, motion durations and easing tokens | `Aurea-Design/design-system/tokens/index.css` | Applications, shell or compositor private palettes |
| Component anatomy, state behavior and accessibility | `Aurea-Design/design-system/components/` and `patterns/` | Per-app copies of common controls |
| Desktop composition and system-surface behavior | `Aurea-Design/DESKTOP-EXPERIENCE-SPEC.md` | Application-owned imitations of launcher, dock, notifications or system chrome |
| Application conventions and command placement | `Aurea-Design/APP-DESIGN-GUIDELINES.md` | App-specific menu systems for shared commands |
| Runtime appearance and accessibility contract | `Aurea-APIs/aurea-desktop-api/src/appearance.rs` | App-local interpretations of system preference |
| Native semantic resolution and reusable controls | `components/aurea-human-interfaces/` | Independent renderer-specific semantic definitions |
| Icon request and resolved presentation contract | `Aurea-APIs/aurea-desktop-api/src/icons.rs` | App-local icon lookup and presentation rules |\n| Icon registry, asset mapping, variants, scale, packaging and fallback | `components/aurea-human-interfaces/` | Shell/compositor-owned icon catalogs or app-private assets |\n| Asset source, provenance and license | Each owning collection under `Aurea-Design/` | Duplicated or undocumented asset copies |
| Window composition, focus, input and output | Compositor | Applications drawing fake system decorations |
| Dock, launcher, Quick Settings and notification presentation | Shell | Compositor-owned product policy or app-owned replicas |
| User preference, persistence and publication | Appearance/settings service | Per-process theme preferences masquerading as system state |

If a value or behavior is needed by more than one surface, first decide which owner should define it. Add it there and expose a stable semantic contract. Do not copy the literal into each consumer.

## Floating-surface implementation contract

The Dock, Launcher, Quick Settings, window-preview panel and individual preview cards are one elevation and material family, not independent renderer themes.

- Canonical values remain in `Aurea-Design/design-system/tokens/index.css`.
- Renderer-independent appearance preferences and semantic identities remain in `Aurea-APIs/aurea-desktop-api/src/appearance.rs`.
- Native token parsing and semantic resolution remain in `components/aurea-human-interfaces/src/theme.rs`.
- The compositor may rasterize and cache backend-specific snapshots, but it must resolve material, radius and elevation from those shared roles. It must not embed private shadow colors, blur radii or theme palettes.
- Panel containers use the strong foreground elevation; individual window preview cards use soft elevation. Both use the same theme and radius family, but their different depth must remain perceptible.
- The same motion progress, scale and opacity must be applied to a surface and its shadow. Transparent shadow padding is part of the transformed geometry and must not drift during entrance, dismissal or reversal.
- Reduced transparency selects the canonical opaque material fallback. Reduced motion changes transition timing, not final geometry or hit-target semantics.
- Cache keys must include every visual input that changes raster output (theme, semantic token revision, dimensions, radius, elevation and content revision). Cache retention and release must cover each new artwork asset independently.

This is an implementation rule for future changes, not a claim that every shell surface already uses the complete pipeline. Update this contract, the Desktop Experience specification and API/Human Interfaces documentation whenever a shared material, geometry or motion role changes.

## Appearance propagation

A system appearance change must propagate as one coherent update:

1. Settings records the user's `System`, `Light` or `Dark` preference.
2. The appearance service resolves the active scheme and accessibility preferences.
3. The Desktop API publishes one immutable appearance snapshot.
4. Shell, compositor and subscribed applications consume that same snapshot.
5. Human Interfaces resolves semantic roles into the canonical visual values.
6. Each renderer translates the shared roles into its backend without changing their meaning.
7. All windows, popups, menus and transient surfaces belonging to a client update without losing focus, navigation, selection, scroll position or entered data.

Applications must read the initial snapshot before their first themed frame, subscribe once, update affected resources atomically and release subscriptions when disposed. Apps may request a system preference through the supported service; they may not silently override the resolved system theme.

## Shared visual grammar

Every system and application surface must use the same underlying rules:

- **Color:** semantic roles for text, surfaces, borders, accent, focus and status. No arbitrary per-app global palettes. Brand colors are reserved for approved brand artwork and must not become generic status or action colors.
- **Typography:** shared UI and display families, consistent hierarchy, weights, line heights and scaling. Monospaced typography is appropriate for terminal/editor content without changing system chrome.
- **Geometry:** shared spacing, control dimensions, hit targets, radii, alignment and density. A terminal tab, settings row and file-manager toolbar may have different layouts, but must feel related.
- **Surfaces and depth:** predictable desktop/window/content/elevated/floating hierarchy, coordinated borders and theme-aware shadows. Do not add a new elevation language inside one app. Use the semantic `ElevationRole` resolver in Human Interfaces: `Soft` for individual cards and ordinary floating content, `Dock` for the Dock shelf, and `Strong` for foreground panels and menus. A child preview card must sit one level below its containing preview panel; do not reuse the panel's strong shadow for every card.
- **Materials:** Mica-like broad window treatments and Acrylic-like floating surfaces only where supported and useful. Keep content readable; provide opaque fallbacks for unsupported or reduced-transparency environments. Floating surfaces must resolve `MaterialRole::FloatingAcrylic` through Human Interfaces and honor the shared reduced-transparency preference.
- **Controls:** buttons, fields, toggles, tabs, menus, dialogs, selection and window chrome use the shared component contracts and the same interaction-state vocabulary.
- **Iconography:** application identity marks are symbol-only. Render the application's own recognizable symbol on a transparent canvas—never inside a square, circle, rounded-square, tile, frame, plate or decorative container. Do not apply renderer masks or automatic icon backgrounds. Use the same canonical symbol in Launcher, Dock, desktop and app listings. This applies to third-party identities and every AureaOS-owned app (for example Firefox is its fox mark alone; Thunderbird is its bird mark alone). AureaOS applications follow the same rule with their own symbols. Interface glyphs are a separate Fluent-inspired family with consistent size, stroke/optical balance and placement; never use an application logo as a generic action glyph.
- **Motion:** common timing/easing families for reveal, dismiss, hover, selection and feedback. Motion must communicate state, not decorate every action. Honor reduced motion.
- **Accessibility:** visible focus, keyboard and pointer access, contrast, scalable text, high-contrast behavior, reduced motion and reduced transparency are system-wide requirements.
- **Localization:** language changes labels and text direction where supported, not command meaning, menu order, layout semantics or interaction behavior.

## Application identity without visual fragmentation

Application icons are not tiles. Their complete visible artwork is the product symbol alone, with transparency around it. A background shape is not allowed even when it is a familiar platform convention. Existing tile-based assets are legacy only and must be excluded from active runtime selection. The Aurea Terminal black circular backing is non-compliant and must be removed from its canonical mark before the icon migration is considered complete.


Each application may own:
- Its name and its distinctive symbol-only application mark, plus domain-specific information architecture and content.
- Specialized workflows, visualizations and data presentation.
- Domain-specific accent treatment only within approved semantic roles and accessible boundaries.
- Custom controls only when the workflow genuinely requires them and the reusable component library has no suitable equivalent.

Each application must inherit:
- System appearance and accessibility state.
- Window chrome and title-bar behavior.
- Typography, spacing, radii, surface/elevation and focus conventions.
- Standard menu structure, shared command wording and keyboard shortcuts.
- Shared controls, dialogs, menus, notifications and feedback patterns.
- Icon semantics, sizing conventions and motion policy.

Aurea Terminal can look like a terminal through its prompt, text grid, syntax, tabs and command workflow. It must not create a second AureaOS window system, private title-bar palette or unrelated chrome geometry. Fides, Quaero, Wallet, Store, Time, Settings and future apps follow the same rule.

## Compatibility tiers

1. **Native first-party:** full appearance-provider integration, shared components and complete Light/Dark/accessibility behavior are mandatory.
2. **AureaOS-compatible third-party:** documented appearance, menu, keyboard, icon and accessibility contracts are available; conformance is expected for native integration.
3. **External applications:** preserve their toolkit and application identity, but provide system integration through supported platform bridges where possible (theme preference, decorations, portals, scaling, notifications and file/open actions). Do not promise pixel-identical rendering where an external toolkit controls its own UI.

Compatibility must be honest and progressive. Missing a shared native component is a reason to implement it centrally, not to let each app invent a substitute.

## Source audit findings

The repository already has a strong foundation: a canonical CSS token file, a renderer-independent appearance API, semantic color/form roles, a native Human Interfaces resolver, application appearance documentation and reusable component specifications.

The source review identified initial duplication; the first code-refactoring pass has now routed the desktop surface, Dock, Launcher/panel artwork, Aurea Terminal chrome and Dock/Launcher transitions through shared semantic contracts. Remaining renderer artwork and full runtime appearance publication are still open:

| Area | Observed source state | Required direction |
|---|---|---|
| Aurea Terminal | Window chrome, controls, tab surfaces, text/accent roles and `WindowMaterials` now resolve from Human Interfaces. Terminal canvas, cursor/selection and ANSI colors remain intentionally application-owned. | Preserve the domain-specific terminal canvas palette; consume shared system roles for all window chrome, controls, materials and motion. |
| Compositor desktop | Desktop Light/Dark surface now resolves `DesktopSurface` through the native Human Interfaces adapter. Launcher and Dock shadows resolve shared elevation roles; panel and Launcher artwork now uses semantic surface, text, accent, focus and status roles. | Continue replacing remaining renderer-local artwork literals and implement actual blur/material rendering from the shared recipes. |
| Shell Dock | Surface, text, border, opacity and radius now resolve from the shared Dock material and semantic roles. Contrast adaptation remains a behavior applied over wallpaper samples. | Keep only Dock-specific geometry and behavior in Shell; consume shared material/elevation roles for all visual values. |
| Native token resolver | `components/aurea-human-interfaces/src/theme.rs` resolves canonical colors, materials, shadows, radii and motion durations/easing from CSS tokens. | Keep all native renderers on this adapter; extend it only with explicit semantic roles and robust parsing. |
| Desktop API | `Aurea-APIs/aurea-desktop-api/src/appearance.rs` exposes theme, palette, form and accessibility roles. | Treat it as the stable renderer-independent contract; evolve it centrally rather than adding app-private appearance contracts. |

These are source-level findings, not claims that the current desktop has failed visually. They identify parallel definitions that can drift as the product evolves.

## Refactoring sequence

1. **Map and freeze ownership:** identify every hard-coded global visual value in shell, compositor and first-party applications; classify it as a true domain-specific content value or a duplicated system value.
2. **Complete semantic contract:** compare CSS tokens with Desktop API roles and native material/geometry resolvers. Add missing roles centrally; do not expose raw CSS parsing to applications.
3. **Unify shell and compositor:** remove duplicated desktop/Dock/window/panel palette values and route them through the shared semantic contract.
4. **Unify first-party apps:** start with Aurea Terminal, then Settings, Fides, Quaero, Wallet, Store and Time. Preserve domain-specific content palettes only where they are intentional and documented.
5. **Unify behavior:** shared components, menus, keyboard shortcuts, focus, hover/pressed/disabled/loading/error states, motion and accessibility. Motion roles and cubic-bezier curves are resolved centrally; reduced motion removes transition time without changing the resulting state.
6. **Define app conformance:** provide a concise integration guide and reference examples for new first-party and compatible third-party applications.
7. **Review visual output:** create comparable Light/Dark reference surfaces and only later validate on real hardware. Source refactoring and visual acceptance are separate completion gates.

## Definition of done

A system or application surface is coherent when:

- It uses canonical semantic tokens and shared component contracts for all global UI.
- Theme changes propagate without a flash, mixed-theme frame or lost application state.
- It has matching Light and Dark hierarchy and supports system accessibility preferences.
- Its typography, spacing, geometry, surfaces, shadows, iconography and motion belong to the AureaOS visual grammar.
- Shared commands and interactions behave identically across applications.
- Domain-specific visual elements are intentional, documented and do not compete with system identity.
- It has an explicit runtime owner and does not duplicate another component's responsibility.

**Do not call the visual system complete because the CSS tokens exist. Completion means every runtime consumer uses the same contract.**
