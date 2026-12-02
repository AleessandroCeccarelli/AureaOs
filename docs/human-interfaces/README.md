

<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Human Interfaces

## Purpose

AureaOS Human Interfaces is the shared design system and first-party Rust UI foundation for AureaOS applications and system surfaces.

Its purpose is to establish a consistent visual language, interaction model, and set of reusable interface foundations across the operating system.

The repository includes design documentation, visual resources, themes, and token definitions. The Rust workspace now also contains the initial `aurea-human-interfaces` crate with logical geometry, semantic widget roles, enabled/focus/selection state, focus ordering, and a per-workspace wallpaper settings view model. This is a toolkit foundation, not yet a rendered or interactive Settings window.

The current approved source of truth for visual values is:

- `aurea-human-interfaces/design-system/tokens/index.css`

Other theme files and design resources should remain aligned with this canonical token definition.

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

## Named visual foundations\n\n- **Aurea Palette** — canonical semantic colors and theme-aware values.\n- **Aurea Form** — shared geometry, radii, surfaces, borders, spacing and proportions.\n- **Aurea Appearance** — system-wide theme and accessibility state, exposed through the Desktop API.\n- **Aurea Lumen** — system-level environmental display color adaptation, separate from the Light/Dark theme.\n\nSee [Aurea Appearance and Aurea Lumen](../architecture/AUREA-APPEARANCE-AND-LUMEN.md) for API ownership and implementation boundaries.\n\n## Design system structure

The design system is intended to provide a shared foundation for:

- **Design tokens:** semantic colors, typography, spacing, borders, and other visual values.
- **Themes:** consistent light and dark appearances.
- **Components:** reusable interface elements and interaction patterns.
- **Guidelines:** accessibility, layout, content, and interaction conventions.
- **Visual resources:** icons, illustrations, wallpapers, prototypes, and other design assets.

The canonical token entry point is:

`aurea-human-interfaces/design-system/tokens/index.css`

Changes to visual values should be made consistently across the token system rather than introducing unrelated values in individual applications.

The future shared UI library should consume these foundations instead of duplicating design decisions in each component. The desktop API exposes the resolved system theme and semantic color-token identifiers; Human Interfaces remains the owner of actual visual values and reusable presentation components.

## Palette

The approved foundation is a blue-gray palette with a soft blue primary accent and a restrained warm accent for identity highlights only.

This replaces earlier references that treated ivory, graphite, and gold as the dominant palette basis.

The palette should remain consistent across light and dark themes while preserving appropriate contrast and readability.

Color usage should follow semantic roles rather than relying on isolated hard-coded values in individual interfaces.

## Font status

The default system font remains **to be defined**.

Aurea Sans is a future candidate and may become the system font if and when it is approved.

Until then, no final system font choice should be presented as definitive in documentation or UI guides.

Typography decisions should consider readability, accessibility, language coverage, rendering quality, and long-term availability.

## Status

Design documentation, visual resources, themes, prototypes, and token definitions are present in the repository.

The design foundations are being organized around a shared source of truth.

The following work remains:

- A native rendering adapter from the semantic `PersonalizationLayout` widget bounds to the compositor GLES artwork path.
- Real pointer and keyboard event routing, including focus traversal and activation.
- Reusable production controls (buttons, radio groups, checkboxes, sliders, text fields and lists).
- Accessible tree exposure and integration testing with assistive technology.
- A rendered Personalization window connected to live compositor wallpaper updates and atomic preference persistence.
- Complete integration of canonical design tokens and final system typography into first-party applications.

The presence of design assets and token definitions should not be interpreted as evidence that a complete graphical desktop or shared application toolkit already exists.

