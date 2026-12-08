<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Human Interfaces — Color System

## Purpose and direction

AureaOS follows the color direction of Windows 11 to preserve continuity for users moving between Windows and AureaOS. The interface uses calm neutral surfaces, clear graphite text, a familiar blue interactive accent, and coordinated light and dark themes.

This is a design-language reference, not a reproduction of Windows artwork, branding, exact layouts or proprietary assets. AureaOS retains its own identity, icons, components and interaction details.

The canonical semantic values live in `aurea-human-interfaces/design-system/tokens/index.css`. Components must consume semantic tokens rather than define private palettes.

## Shared interactive colors

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `accent-primary` | `#0078d4` | `#60cdff` | Primary actions, selected controls and links |
| `accent-strong` | `#0067c0` | `#4cc2ff` | Strong interactive emphasis |
| `accent-soft` | `rgba(0, 120, 212, 0.12)` | `rgba(96, 205, 255, 0.14)` | Subtle selection and hover surfaces |
| `focus` | `#005fb8` | `#60cdff` | Keyboard focus indication |

The accent is functional: it identifies interactive and selected states. It is not a decorative background for entire windows or large content regions.

## Light theme

| Token | Value | Use |
| --- | --- | --- |
| `surface-desktop` | `#f3f3f3` | Neutral desktop canvas |
| `surface-window` | `#ffffff` | Main window surface |
| `surface-panel` | `rgba(249, 249, 249, 0.82)` | Floating and grouped panels |
| `surface-elevated` | `#f9f9f9` | Raised content sections |
| `text-primary` | `#1a1a1a` | Main text |
| `text-secondary` | `#424242` | Supporting text |
| `text-muted` | `#707070` | Metadata and tertiary text |
| `border-subtle` | `rgba(0, 0, 0, 0.08)` | Subtle boundaries |
| `border-strong` | `rgba(0, 0, 0, 0.14)` | Stronger boundaries |

## Dark theme

| Token | Value | Use |
| --- | --- | --- |
| `surface-desktop` | `#202020` | Neutral dark desktop canvas |
| `surface-window` | `#2b2b2b` | Main window surface |
| `surface-panel` | `rgba(43, 43, 43, 0.88)` | Floating and grouped panels |
| `surface-elevated` | `#333333` | Raised content sections |
| `text-primary` | `#f5f5f5` | Main text |
| `text-secondary` | `#d6d6d6` | Supporting text |
| `text-muted` | `#a0a0a0` | Metadata and tertiary text |
| `border-subtle` | `rgba(255, 255, 255, 0.08)` | Subtle boundaries |
| `border-strong` | `rgba(255, 255, 255, 0.14)` | Stronger boundaries |

## Surfaces, depth and materials

The Windows 11 visual language is the primary reference for AureaOS surfaces: quiet neutral layers, clear separation between desktop and windows, familiar rounded geometry, subtle borders and soft elevation. This applies equally to Light and Dark.

- **Mica-like surfaces:** use a restrained, wallpaper-aware neutral material for broad window and desktop surfaces when backdrop sampling is reliable.
- **Acrylic-like surfaces:** use controlled translucency and blur for transient or floating UI such as menus, launcher panels, notifications, quick settings and the Dock.
- **Opaque fallback:** when transparency is disabled, unsupported or too expensive, replace materials with the matching semantic opaque surface without changing layout or contrast.
- **Layering:** desktop, normal windows, elevated dialogs, menus and shell overlays must have a consistent elevation order.
- **Shadows:** use the shared soft and strong shadow tokens according to elevation. Keep shadows diffuse and theme-aware; do not use them as the only boundary cue.
- **Borders and radii:** use shared subtle/strong borders and radius tokens. Do not introduce one-off corner shapes or arbitrary shadow recipes in individual apps.

Never rely on wallpaper color or backdrop sampling to provide text contrast. Foreground colors must remain legible over every material in both themes.

## Text color and hierarchy

AureaOS is intentionally not monochrome. Text uses semantic roles according to purpose: primary for normal content, secondary for supporting explanations, muted for metadata, and the interactive accent for links or actionable inline text. Success, warning and critical colors are reserved for actual status communication. Accent and status colors must not be used as decoration for long body copy or entire content regions. Text on a filled action uses its paired foreground token (`--aurea-button-primary-text`).

Colored text must remain readable in both themes and all interaction states. Links need a non-color cue such as underline on hover/focus or a clear interactive affordance. Status text must be paired with an icon, label or other non-color cue.

## Status colors

Success, warning and critical colors communicate state only. They must be paired with labels, icons or other non-color cues and must not be confused with the primary interactive accent.

## Geometry and typography

Use shared semantic radius, spacing, typography and shadow tokens. Keep window and control geometry familiar and restrained, consistent with the Windows 11 continuity goal. Do not copy Windows system icons or brand artwork.

## Accessibility and theme behavior

- Light and Dark retain the same information hierarchy and interaction model.
- Maintain readable contrast for text, icons, boundaries and focus indicators.
- Selected, hover, pressed and focus states remain distinguishable without color alone.
- Respect reduced-transparency and reduced-motion preferences.
- Prefer opaque neutral surfaces when transparency harms readability or performance.

## Application consumption

First-party applications use the shared `AppearanceProvider` and `SemanticColorRole` contract from `aurea-desktop-api::appearance`. The semantic role maps to the canonical token name; applications must not copy palette values into private theme files. See [Application Appearance Contract](APPLICATION-APPEARANCE-CONTRACT.md) for lifecycle, subscription, accessibility and native-renderer integration rules.

## Native renderer style API

Native Rust components should use the shared Human Interfaces resolver instead of embedding shadow, radius or material constants:

- `resolve_color` / `resolve_color_token` for solid semantic colors.
- `resolve_shadow` with `ElevationRole` for theme-aware elevation.
- `resolve_radius` with `RadiusRole` for canonical corner geometry.
- `resolve_material` with `MaterialRole` for shared Mica-/Acrylic-like surface recipes, including solid layers, elevation, blur/saturation hints and an opaque fallback.

These functions read the canonical CSS token file. A renderer remains responsible for drawing gradients, sampling/backdrop blur and compositing. If `reduced_transparency` is enabled, use the material's opaque fallback and do not apply backdrop blur. If a backend cannot provide the requested effect, use the same fallback rather than inventing a different surface.

## Source of truth

The canonical color and surface values are in `aurea-human-interfaces/design-system/tokens/index.css`. Legacy theme files are compatibility wrappers only and must not define a competing palette.
