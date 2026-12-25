<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Human Interfaces — Status and Completion Roadmap

**Baseline:** repository main, 11 December 2026. This roadmap separates approved design direction, retained source assets, pending production work and runtime integration. Dated progress notes below are historical snapshots unless explicitly refreshed. It does not claim that source assets or prototypes are installed or validated on hardware.

## Product direction

AureaOS follows **Windows 11 aesthetics, macOS-level coherence, AureaOS identity throughout**.

Windows 11 is the primary aesthetic reference: neutral light/dark palettes, familiar blue accents, gradients, layered soft shadows, rounded geometry, subtle borders, translucent Mica/Acrylic-like materials, restrained blur/saturation, Fluent-inspired controls and polished short transitions.

macOS is the primary coherence and integration benchmark: shared components, consistent behavior across applications, one authoritative provider for each system capability, unified preferences, coordinated notifications and deep OS/application integration. This is an architectural requirement, not a secondary visual influence.

KDE Plasma may inform functional choices such as the floating dock and workspace flexibility. AureaOS owns its brand, symbols, typography and implementation. Reuse principles, not proprietary artwork, logos or exact branded assets. The canonical token file remains the single source for actual values.

## System-wide visual consistency

The binding cross-system contract is [Visual Consistency and App Integration](VISUAL-CONSISTENCY-AND-APP-INTEGRATION.md). It records the current source-level palette duplication in Aurea Terminal, the compositor desktop theme and the Shell Dock, and defines the staged consolidation path. Source refactoring is not complete merely because the canonical CSS tokens and appearance API exist.

## Canonical design authority

The hierarchy is documented in [Human Interfaces](README.md) and [Design System](design-system/README.md):

1. design-system/tokens/index.css — sole canonical CSS token source.
2. DESKTOP-EXPERIENCE-SPEC.md — overall desktop and shell experience.
3. APP-DESIGN-GUIDELINES.md — shared first-party application conventions.
4. design-system/components/ — reusable component contracts.
5. design-system/patterns/ — recurring compositions and workflows.
6. design-system/KEYBOARD-AND-COMMAND-CONVENTIONS.md — shortcut and command ownership.
7. Collection READMEs — asset-specific formats, provenance, licensing and integration status.

## Current inventory

| Area | Present in repository | Remaining work |
|---|---|---|
| Brand | Rome-inspired identity and presentation artwork | Canonical vector logo package and formal usage guidance |
| Design system | Canonical light/dark CSS tokens, six component specifications, four interaction patterns and shortcut conventions | Review completeness, examples, previews and native implementation |
| Application icons | Quaero, Fides, Aurea Wallet, Aurea Store, Aurea Time and Aurea Terminal; complete-tile and transparent-symbol variants. Aurea Update artwork is retained but not approved as a standalone app icon. | Export pipeline, previews and runtime integration |
| Launcher/system artwork | Dedicated AureaOS launcher tile and transparent symbol; legacy system artwork preserved | Review legacy assets separately; define system icon usage |
| Fides folders | v5 family with 14 semantic locations, light/dark variants, open/drop states and SVG sprite | Runtime loading and visual validation in Fides |
| Symbols | 93 retained Fluent UI concepts and 186 SVG source files; native semantic mapping currently covers 92 concepts. Dock status now has Speaker 2, Speaker Mute and WiFi 2 Regular/Filled pairs. | Map the one remaining retained concept; finish shared API, unavailable-variant behavior and application-facing loader |
| Cursors | 26 cursor roles across 52 original SVG masters; generated AureaOS-Light and AureaOS-Dark Xcursor themes are built into the Fedora image; legacy compositor cursor integration was removed; reconnect themed cursor loading through the native renderer after its ownership contract is complete | Validate pointer visibility, hotspot, scaling and animation on physical DRM/GLES hardware |
| Fonts | Noto Sans, Noto Color Emoji, Noto Sans Math, Noto Sans Symbols 2 and Source Code Pro with upstream notices; shared outline-font shaping and grapheme-safe fallback are implemented in the compositor | Complete the dedicated Noto Color Emoji color-glyph rasterization/compositing path; validate broad emoji sequences, fallback coverage, scaling and runtime packaging; proprietary Aurea Sans is deferred |
| Sounds | 16 original procedural source effects plus review preview, manifest, usage guide and license | Runtime OGA conversion, event completion, listening review and shell integration |
| Wallpapers | Eight wallpaper images | Validate dimensions, image quality, focal points and multi-display crops |
| Illustrations | Four original SVG illustrations | Add only when a real product flow requires them |
| Textures | Theme-aware CSS surface treatments | Contrast and reduced-transparency review |
| Prototypes | Two desktop HTML prototypes and one concept image | Reconcile with the desktop specification; keep simulated actions clearly identified |
| Previews | Reserved preview directories | Create useful review galleries from approved sources |

## Existing foundations

- [x] Product design principle and reference roles documented.
- [x] Desktop experience and application design specifications present.
- [x] Shared keyboard and command conventions documented.
- [x] Canonical CSS token source established.
- [x] Core component specifications: buttons, dialogs, menus, selection controls, text fields and window chrome.
- [x] Core patterns: desktop shell, application navigation, feedback/notifications and forms/settings.
- [x] Original application icon pairs and launcher icon pair retained.
- [x] Fides folder artwork v5 retained with license.
- [x] Curated Fluent UI source subset retained with upstream MIT license.
- [x] Twenty-six cursor roles with 52 original light/dark SVG masters retained.
- [x] Wallpapers, illustrations, textures and original procedural sound sources retained.
- [x] Temporary font families retained with upstream notices.
- [x] Desktop prototypes retained separately from production sources.

## Consolidation and maintenance

- [x] resources/ is the canonical home for wallpapers, illustrations, textures and sounds.
- [x] Brand presentation artwork has a dedicated brand/ collection.
- [x] Third-party and original AureaOS license boundaries are documented.
- [x] design-system/tokens/index.css is the sole CSS token authority.
- [x] Human Interfaces overview and collection READMEs aligned to the current asset inventory.
- [x] Aurea Update clarified as a Settings function, not a standalone launcher application; its existing icon files are retained pending a separate asset-use decision.
- [x] Aurea Sans explicitly deferred from the current milestone.
- [x] Validate the Human Interfaces index links and align its source inventories with the repository tree.
- [ ] Audit SPDX headers and third-party notices across the full collection.
- [ ] Review SVG source integrity and generated-output separation.

## Current priorities

### 1. Finish documentation and source hygiene

- [ ] Validate relative links and ensure inventories match the actual repository tree.
- [ ] Check duplicate, obsolete or misleading status statements.
- [ ] Confirm every retained third-party asset has its upstream license and notice.
- [ ] Keep legacy artwork untouched until its replacement or retirement is explicitly decided.

### 2. Consolidate the visual system

- [ ] Review canonical tokens for naming consistency, missing semantic roles and duplicate values.
- [ ] Ensure compatibility theme files only delegate to canonical tokens.
- [ ] Check component and pattern specifications for overlapping or contradictory rules.
- [ ] Define consistent focus, disabled, loading, error, selected and pressed states.
- [ ] Complete contrast, keyboard, scalable-text, reduced-motion and reduced-transparency guidance.
- [ ] Produce a compact light/dark reference preview of the approved design language.

### 3. Complete reusable asset integration

- [ ] Define reproducible icon export sizes and validation; keep SVG masters unchanged.
- [ ] Verify symbol mappings against exact retained source files and variants.
- [x] Generate the Light/Dark Xcursor themes during Fedora image configuration and integrate asynchronous theme loading plus a built-in fallback into the native AureaOS renderer after the renderer service is implemented.
- [ ] Validate pointer visibility, hotspot alignment, scaling and animation on physical DRM/GLES hardware.
- [ ] Convert approved sound sources to runtime event files and complete the event mapping.
- [ ] Validate wallpaper dimensions, quality and display crops.
- [ ] Package assets only through their owning runtime/build components.

### 4. Connect the design to the desktop

- [ ] Implement shared native components once and reuse them across first-party applications.
- [ ] Connect theme tokens and appearance changes to the native shell.
- [ ] Integrate launcher, dock, menus, dialogs, notifications and system panels with their actual services.
- [ ] Reconcile prototypes with the canonical desktop experience specification.
- [ ] Validate the initial wallpaper, desktop icon and pointer on the first physical DRM/GLES boot.
- [ ] Implement and validate the functional dock and launcher.
- [ ] Validate first-login workflows on supported hardware.
- [ ] Compile and validate the initial system-wide OpenGL ES Night Light output path on physical DRM/OpenGL ES hardware; source integration now composes the complete scene (including background) into an optional intermediate image and applies a cached per-format final color pass, with direct-scanout fallback when unsupported.
- [x] Establish the shared lock-free shell-to-compositor display policy channel through the desktop API and Wayland server state.
- [x] Connect the display policy to the final OpenGL ES output stage in source; capability status is not yet exposed to the shell.
- [ ] Complete schedule activation service and persistence.
- [ ] Add Night Light controls to Settings → Appearance and the right-side Quick Settings panel, sharing one authoritative preference state.

## Explicitly deferred

- **Aurea Sans:** original typeface design and production are not part of the current milestone. Retain the existing licensed development fonts and revisit proprietary typography later.
- New decorative illustrations, additional icon families and speculative components: add only when a concrete product requirement exists.
- Any standalone Aurea Update application: update management belongs in Settings under the current product direction.

## Runtime ownership

- **Compositor:** windows, focus, input, cursor presentation, workspaces and placement; output color policy is received through the shared desktop API and connected to the initial final OpenGL ES processing stage in source, pending compilation and hardware validation.
- **Shell:** dock, launcher, overview, Quick Settings and notification presentation.
- **System services:** network, audio, power, display, appearance and notification state.
- **Fides and Quaero:** file-management and search workflows.
- **Packaging/build components:** installation and discovery of wallpapers, icons, fonts, cursors and sounds.

A design preview or source asset must never be reported as a working runtime feature.

## Completion criteria

A collection is ready for runtime integration only when its source, provenance, license, format, generation path, output format, accessibility behavior and runtime owner are known. Runtime integration additionally requires reproducible packaging and target-system validation.

**Destination:** one coherent, original and accessible AureaOS visual language, centrally maintained and consistently consumed by the shell and first-party applications.


## Desktop shell progress — 4 December 2026

The compositor contains initial Dock and Launcher artwork, not a finished shell UI. The shell-owned Dock presentation snapshot is now the source of truth for surface tint, opacity, border, foreground and radius; the compositor consumes those values for both Dock and Launcher rather than selecting a duplicate palette. Light uses neutral `#F3F3F3`, Dark uses neutral `#202020`, base opacity is 78%, and the shared radius is 12 logical pixels.

The Dock motion path is now shared between Shell and compositor: a 180 ms reveal, 150 ms retract and 12 logical-pixel vertical travel use cubic easing and interruption-safe reversal. The GLES Dock plate and Aurea mark consume the sampled opacity and offset, and the event loop requests frames while the transition is active. Auto-hide pointer reveal is connected to each enabled output's lower edge and keeps the Dock visible while the pointer remains in its interaction band. Fullscreen-aware Intelligent visibility and keyboard reveal remain incomplete. The Launcher has a separate 220 ms shared transition, eased open/close, sampled reversal, GLES opacity/scale presentation and animation-driven output redraws.

The Launcher now renders a static search field and the section headings “Preferiti” and “Tutte le applicazioni” over the approved Colosseum artwork. Search input, application entries/grid, Quaero, focus/navigation and application activation are not implemented. Quaero and Fides remain planned applications, deliberately deferred until the base desktop is demonstrated. The lower-right power controls have source-level pointer-to-Shell integration and a native confirmation path. The current commit passed all four jobs in CI run `47314904682`; this does not validate an ISO or physical display. Remaining shell work includes visible Dock sections, previews, system status/Quick Settings, fullscreen-aware Intelligent visibility and keyboard-triggered Auto-hide reveal. Do not mark the Dock/Launcher complete.


## Status update — 10 December 2026

This audit was baselined on 15 November and its desktop progress section is dated 4 December. Treat those dates and the checklist as a historical audit snapshot, not as the live desktop status. During the December 7–8 hardware session the AureaOS desktop was observed running on the Lenovo without visible flicker. The Launcher opened from the keyboard (A and Super); the contextual menu was visible, but its entries were not operational. Touchpad single-tap behavior, Launcher visual design, Dock completion and tiling with a real application window remain open user-observed items.

The next Human Interfaces work should therefore distinguish three states in each checklist row: design/specification complete, source/runtime integration complete, and physical interaction verified. Do not mark a feature complete merely because artwork, a view model, a hit-test region or a compositor draw path exists. Update this audit's individual checklist rows as each interaction is actually completed and verified; this note supersedes only the blanket implication that the desktop has never been displayed on hardware.
