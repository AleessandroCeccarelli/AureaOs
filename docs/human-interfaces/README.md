<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Human Interfaces

## Purpose

AureaOS Human Interfaces is the shared design system and first-party Rust UI foundation for AureaOS applications and system surfaces.

Its purpose is to establish a consistent visual language, interaction model, and set of reusable interface foundations across the operating system.

## Authority and ownership

The repository has two complementary homes with distinct responsibilities:

- **`Aurea-Design/`** is the canonical design authority for visual specifications, editable artwork, third-party reference assets, generated design resources and design tokens. Start with [Aurea-Design README](../../Aurea-Design/README.md).
- **`docs/human-interfaces/`** documents native UI contracts, implementation boundaries and the relationship between the design system and the Rust toolkit.
- **`components/aurea-human-interfaces/`** contains the native Rust implementation. Its crate is renderer-independent and currently provides geometry, semantic widget roles and states, focus ordering, localization primitives, symbol mapping, theme-token resolvers and a wallpaper Personalization layout/view model.

The canonical CSS token source is `Aurea-Design/design-system/tokens/index.css`. Compatibility theme files must not introduce a competing palette. Native Rust resolvers consume the canonical file at compile time; this does not by itself provide a live cross-process appearance service or render UI.

Specifications define intended behavior. They are not implementation evidence. Asset inventories likewise do not prove packaging, rendering or hardware validation.

## Core principles

- **Consistency:** shared components follow common design and interaction rules.
- **Clarity:** interfaces remain readable, understandable, and easy to use.
- **Context:** each application adapts to its purpose while preserving the shared system language.
- **Accessibility:** components support readable text, strong contrast, and accessible interaction.
- **Reusability:** common UI behavior should be implemented once and reused across the system.
- **Maintainability:** shared components should evolve without unnecessary duplication.
- **Modularity:** design foundations and reusable components should remain independent of individual applications wherever practical.
- **Predictability:** similar actions should behave consistently across system surfaces.

## Scope

The shared visual contract applies to first-party desktop and system components. The native toolkit and all first-party graphical controls are to be implemented in Rust. They must not depend on GNOME, KDE Plasma, Xfce or another desktop-environment framework.

App-specific layouts may differ, but applications should share:

- Semantic design tokens.
- Light and dark themes.
- Spacing, layout rhythm, and structural rules.
- Typography rules once the system font is selected.
- Keyboard navigation and accessible interaction patterns.
- Product names and plain-language user-facing copy.
- Consistent states, feedback, and interaction behavior.

The design system should provide common foundations without forcing every application into an identical layout.

## Named visual foundations

- **Aurea Form** — shared geometry, radii, surfaces, borders, spacing and proportions.
- **Aurea Appearance** — system-wide theme and accessibility state, exposed through the Desktop API.
- **Aurea Lumen** — system-level environmental display color adaptation, separate from the Light/Dark theme.

The canonical color direction is Windows 11-inspired: neutral light/dark surfaces, graphite text and a familiar blue accent for interactive states. AureaOS retains its own identity and does not copy Windows artwork or branding. See [Aurea Appearance and Aurea Lumen](../architecture/AUREA-APPEARANCE-AND-LUMEN.md) for API ownership and implementation boundaries.

## Design system structure

The design system provides a shared foundation for design tokens, themes, reusable component contracts, interaction patterns, accessibility guidance and visual resources. The design specifications and asset collections are indexed by [Aurea-Design](../../Aurea-Design/README.md).

The canonical token entry point is:

`Aurea-Design/design-system/tokens/index.css`

Changes to visual values belong in that file rather than in individual applications or compatibility theme wrappers.

## Application integration contract

All first-party applications must follow the [Application Appearance Contract](APPLICATION-APPEARANCE-CONTRACT.md). They request the resolved theme and accessibility state through `aurea-desktop-api::appearance::AppearanceProvider`, then consume semantic color roles owned by Human Interfaces. Applications must not define private system palettes or hard-code theme colors.

## Font status and system policy

AureaOS has one system-wide default font family, selected by Human Interfaces and distributed through the shared font catalog. Users can change the family in Settings to any font family installed and available in that catalog. First-party applications must consume the resolved system typography preference; they must not silently impose an application-specific default family. Applications may still define semantic text roles, sizes, weights and layout constraints appropriate to their function.

The final default family remains **to be selected**. The current Noto Sans token mapping is a bundled development/runtime choice, not a final system-font approval. Aurea Sans is deferred and is not the current font milestone. See [font resources](../../Aurea-Design/fonts/README.md).

## Implementation status

Design documentation, visual resources, themes and token definitions are present. The Rust crate is an initial toolkit foundation, not a complete widget toolkit or rendered Settings application.

The following work remains:

- A native rendering adapter from semantic `PersonalizationLayout` widget bounds to the compositor GLES artwork path.
- Real pointer and keyboard event routing, including focus traversal and activation.
- Reusable production controls (buttons, radio groups, checkboxes, sliders, text fields and lists).
- Accessible tree exposure and integration testing with assistive technology.
- A rendered Personalization window connected to live compositor wallpaper updates and atomic preference persistence.
- Complete integration of canonical design tokens and final system typography into first-party applications.
- Runtime appearance policy, persistence and delivery across separate application processes.

The AureaOS desktop has been observed running on physical Lenovo hardware, while the shared Human Interfaces toolkit and complete Settings experience remain under development. The presence of design assets and token definitions must not be interpreted as evidence that every shared control is rendered, interactive, accessible or integrated into all applications.
