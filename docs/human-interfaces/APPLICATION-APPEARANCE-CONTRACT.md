<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application Appearance Contract

## Purpose

Every first-party application and system surface must share the visual language owned by AureaOS Human Interfaces. Applications request system appearance through `aurea-desktop-api::appearance`; Human Interfaces owns the canonical visual values and presentation rules.

This contract is shared, not copied. An application must not introduce a competing global palette or silently override the user's system appearance.

## Ownership

- **AureaOS Human Interfaces** owns canonical color values, semantic token definitions, typography, spacing, radii, surfaces, component behavior and accessibility guidance.
- **Aurea Desktop API** owns renderer-independent identifiers and contracts: theme preference, resolved scheme, semantic color roles, form roles and accessibility state.
- **Shell / Appearance service** owns user preferences, automatic theme policy, persistence and publication of appearance changes.
- **Applications** consume the published appearance and request semantic roles. They do not own system-wide palette decisions.
- **Compositor / renderer adapters** translate semantic presentation into backend-specific drawing without changing the meaning of a token.

## Requesting appearance

A compatible application should receive an `AppearanceProvider` from its host during construction or service setup. It must:

1. Read `snapshot()` before its first themed frame.
2. Use `snapshot.color_scheme` and the accessibility flags to select the matching presentation.
3. Subscribe once and retain the receiver for subsequent changes.
4. Rebuild only affected style resources when a new snapshot arrives.
5. Apply the same update atomically to all windows and popups belonging to the application.
6. Release the receiver when the application or view is disposed.

The provider is read-only for applications. Theme changes are requested through the system settings/service API, never by mutating a local copy and pretending it is the system state.

## Semantic color rules

Use `SemanticColorRole::token_name()` to identify the canonical Human Interfaces token. The role is stable; its concrete color value may evolve with the palette and theme.

| Content / purpose | Semantic role |
| --- | --- |
| Main text | `PrimaryText` |
| Supporting text | `SecondaryText` |
| Metadata and tertiary labels | `MutedText` |
| Links and text actions | `LinkText` |
| Text on primary action buttons | `TextOnAccent` / `PrimaryButtonText` |
| Main desktop, window and panel backgrounds | `DesktopSurface`, `WindowSurface`, `PanelSurface` |
| Raised content | `ElevatedSurface`, `StrongSurface` |
| Primary action / selected state | `PrimaryAccent` |
| Strong action emphasis | `StrongAccent` |
| Subtle selection / hover | `SoftAccent` |
| Keyboard focus | `Focus` |
| Success, warning and critical state | `Success`, `Warning`, `Critical` |
| Controls and primary buttons | `ControlFill*`, `ControlHoverOverlay`, `ControlPressedOverlay`, `ControlBorder*`, `PrimaryButton*` |
| Shared shell surfaces | `DockSurface*`, `PanelSurfaceStrong`, `NotificationSurface`, `GlassSurface` |

### Colored text

AureaOS is not a monochrome interface. Color is available for meaningful hierarchy and communication:

- Ordinary body text uses `PrimaryText`; supporting copy uses `SecondaryText`; metadata uses `MutedText`.
- Links and actionable inline text use `LinkText`, with hover, pressed and focus feedback.
- Success, warning and critical colors are reserved for corresponding states. Pair them with an icon, label or shape; never communicate meaning through color alone.
- The interactive accent may highlight selected values or important actions. Do not color entire paragraphs or large surfaces with the accent.
- Do not use status colors as decorative brand colors.
- Text placed on a filled control must use that control's paired foreground role, not an assumed black or white value.
- Disabled content must remain perceivable and must not be represented only by lowering opacity until it becomes unreadable.

## Motion behavior

Motion is a shared system contract, not an application preference that each app tunes independently.

| Intent | API role | Token family |
| --- | --- | --- |
| Hover and short feedback | `MotionRole::Hover` | `--aurea-motion-hover`, standard easing |
| Tab/selection and ordinary changes | `MotionRole::Standard` | `--aurea-motion-standard`, standard easing |
| Window, panel and Dock entrance | `MotionRole::Entrance` | `--aurea-motion-entrance`, entrance easing |
| Window, panel and Dock dismissal | `MotionRole::Exit` | `--aurea-motion-exit`, exit easing |

Human Interfaces resolves these tokens into the Desktop API's renderer-independent `MotionStyle` (duration plus cubic-bezier control points). A zero duration applies the final state immediately. The resolved `reduced_motion` preference must be passed to the resolver; do not replace the transition with a different behavior or leave the surface in an intermediate state.

The Shell publishes the resolved entrance/exit policy to the shared Dock/Launcher presentation controller. First-party applications consume the same roles for their own transitions. Keep motion short, purposeful, interruptible and non-blocking.

## Theme behavior

- Support `System`, `Light` and `Dark` preferences through the shared contract.
- `System` follows the resolved system scheme; applications must not independently guess from the clock, wallpaper or display temperature.
- Light and Dark preserve the same hierarchy and semantic meaning. Do not invert colors mechanically.
- Theme updates must not reset navigation, user input, selection, scroll position or application state.
- Avoid flashing the old theme during a transition; update related surfaces and text together.
- Do not assume fixed hex values, RGB values, corner radii or opacity. Consume semantic tokens.

## Accessibility and contrast

- Respect `high_contrast`, `reduced_motion` and `reduced_transparency` from the appearance snapshot.
- Maintain readable foreground/background contrast in both schemes and in every interactive state.
- Focus must be visible and distinct from hover and selection.
- Never rely on color alone for status, errors, selection or validation.
- Reduced transparency replaces glass surfaces with opaque semantic surfaces; it must not remove content or borders needed for comprehension.
- Reduced motion removes or simplifies nonessential transitions without changing their result.

## Components and visual consistency

Use shared Human Interfaces controls and patterns whenever available. If a component does not yet exist, follow the same semantic roles and interaction rules and contribute the reusable component to Human Interfaces rather than creating an application-specific clone.

### Windows 11 continuity baseline

Windows 11 is the primary visual continuity reference for the complete AureaOS desktop. This is a strong design target, not a requirement to copy Windows branding, proprietary artwork or exact screen layouts.

Every first-party surface must feel like part of one coherent environment:

- **Light and Dark themes:** both are first-class, fully designed schemes. Preserve the same hierarchy, recognizable accent behavior and component identity; do not create a simple color inversion.
- **Color and typography:** use calm neutral foundations, familiar blue interactive emphasis, clear text hierarchy and restrained semantic status colors. Avoid monochrome interfaces and arbitrary decorative rainbow text.
- **Surfaces and depth:** distinguish desktop, window, elevated content, menus and floating shell surfaces through coordinated fills, subtle borders and layered shadows.
- **Materials and effects:** use Mica-like backdrop treatments for broad window surfaces and Acrylic-like translucency for transient or floating surfaces where the compositor supports them. Provide stable opaque fallbacks when transparency is disabled, unsupported or too expensive.
- **Geometry:** use familiar rounded window and control shapes, consistent radii, spacing and alignment. Avoid mixing unrelated corner, border or elevation languages.
- **Shadows:** use soft, layered elevation to communicate stacking and focus. Shadows must adapt to the theme and must not become harsh outlines or substitute for accessible boundaries.
- **Motion:** transitions should be short, smooth and consistent across launcher, Dock, window management, menus, notifications and settings. Respect reduced-motion preferences.
- **Interaction states:** hover, pressed, selected, focused, disabled and active states must be visually distinct and consistent across all applications.

The same component must remain recognizably the same component in Light and Dark. A theme switch changes its materials and contrast, not its identity or layout.

Applications may have distinct layouts and content identities. They must still share system typography, semantic colors, focus behavior, control states, spacing rhythm, elevation, materials and motion/accessibility policy.

Brand artwork may use its approved identity colors. Brand colors do not become general-purpose text, button or status colors.

## Current implementation boundary

The Rust API defines `AppearanceSnapshot`, `AppearanceProvider`, `AppearanceController`, `SemanticColorRole`, `MotionRole`, `MotionStyle`, token-name mapping and form-role mapping. `AppearanceController::new` requires an initial resolved snapshot; `subscribe` immediately delivers that snapshot and then future changes; `publish` broadcasts only changed snapshots and prunes disconnected receivers. Human Interfaces owns the canonical CSS token file.

The in-process publisher is implemented. Human Interfaces exposes native style resolvers that read the canonical CSS token file at compile time without duplicating palette values. `resolve_color` / `resolve_color_token` resolve flat colors; `resolve_shadow` resolves semantic elevation shadows; `resolve_radius` resolves shared corner radii; `resolve_material` returns shared fill, border, highlight, shadow, radius, blur/saturation hints and opaque fallback for Mica-/Acrylic-like surfaces; and `resolve_motion` resolves shared duration/easing pairs while honoring reduced motion. Gradient fills and actual backdrop rendering remain renderer responsibilities. This avoids copying palette values into Rust. The concrete system policy owner, persistence and delivery to separate application processes remain separate integration tasks. A token identifier is not itself an RGBA value. Until that runtime bridge is connected, do not claim that every native application automatically receives live theme updates. Applications using the shared CSS token file can consume the semantic CSS variables directly.

## Non-negotiable rule

**An application may choose its layout; it may not invent a second AureaOS design system.**


## Shared window style and behavior

Top-level windows, dialogs and system-owned window surfaces follow
`aurea_desktop_api::window_style::WindowStyleSnapshot`. This is the common
renderer-independent policy contract; Human Interfaces remains the sole owner
of concrete colors, radii, materials, shadows and motion token values.

The contract covers:

- **Behavior:** activation, caption dragging, maximize/restore, compositor-owned
  resize and caption controls, and one global keyboard-focus target.
- **Surface:** semantic surface and border roles, form role, corner radius,
  border width and elevation class.
- **Focus:** enabled state, semantic focus color, border width, corner radius
  and optional high-contrast keyline. Focus follows keyboard ownership, never
  pointer hover, selection or Dock preview.
- **Elevation:** separate semantic levels for ordinary windows, floating
  windows, dialogs and menus. Native renderers resolve these through the
  Human Interfaces elevation/material resolvers rather than embedding shadow
  colors or palette-specific blur values.
- **Motion:** shared hover, standard, entrance and exit profiles. Reduced motion
  resolves transitions to immediate state changes without changing behavior.
- **Appearance:** the same Light/Dark scheme, Aurea palette, form profile and
  accessibility flags used by the rest of the desktop.

First-party applications must consume the host-provided read-only style and
appearance snapshots. They must not publish competing system-wide values or
silently replace semantic roles with private palette literals. The compositor
owns system decorations, keyboard focus, stacking and window lifecycle;
applications own their document and content surfaces while using the shared
tokens and component rules.

A style snapshot is applied atomically to every window and popup belonging to
the same application. A theme or accessibility change must not leave a mixture
of old and new styles on screen. Applications that cannot resolve a requested
token must report the missing style rather than silently substitute a
different global palette.

The in-process `WindowStyleController` and `AppearanceController` are shared
contracts, not a completed cross-process service. The Shell/Appearance service
must remain the single policy owner, persist user preferences, publish resolved
snapshots, and deliver them to separately running applications through the
desktop service transport. Until that bridge is implemented, do not claim that
every external application receives live updates automatically.



### Light/Dark backdrop material parity

The compositor's output-local Acrylic material selection now follows the same
resolved Light/Dark theme and reduced-transparency state as the rest of the
desktop. Light mode retains the cool, bright Acrylic tint; Dark mode uses a
graphite surface with a restrained cool-blue bias rather than reusing the
Light tint or mechanically inverting its channels. When reduced transparency
is enabled, the selected material becomes fully opaque with zero blur.

Material selection does not change geometry, component identity, elevation
or motion. Launcher, Dock and Quick Settings continue to use their existing
shared panel radius, shadow and entrance/exit contracts. Quick Settings now
samples the output-local GPU Acrylic backdrop beneath its separate sharp
foreground layer. Its backdrop alpha is clipped with the canonical 12px
logical panel radius, producing a Windows 11-like medium curve: visibly
rounded without the broad, capsule-like corners associated with other desktop
styles. The mask is evaluated in aspect-correct output coordinates, so corners
remain circular on ultrawide and portrait displays. The popover width is
output-relative, capped at 420 logical pixels, and reduced as needed to retain
16 logical-pixel side gutters on compact displays; its shadow geometry uses
the same resolved width. If capture or processing fails, or reduced
transparency is active, the panel uses its opaque semantic surface instead.

### Native compositor token adapter progress

The DRM compositor now resolves the window material recipe, window corner
radius, soft/strong elevation shadows and hover/standard/entrance/exit motion
profiles from Human Interfaces when constructing the immutable render scene.
The resulting values are carried in `WindowStyleSnapshot`; the native caption
renderer consumes the shared surface, border and semantic text/hover colors.
There are no private Light/Dark caption color fallbacks.

This is token resolution and contract propagation, not a claim that every
effect is already drawn. Per-window blurred shadow composition, rounded
clipping of the complete client surface tree, runtime accessibility snapshot
injection and live cross-process appearance delivery remain separate work.


### Native window elevation renderer

The compositor now has a dedicated `gles/window_shadow.rs` renderer. It
resolves the active semantic Soft/Strong shadow recipe through Human Interfaces,
rasterizes a rounded-rectangle shadow into a renderer-local texture, and places
it behind the client surface tree. Geometry and theme recipes are cached with
a bounded 24-texture LRU; oversized surfaces are skipped rather than creating
unbounded allocations. The cache is released with the DRM output lifecycle.

This first pass provides a real soft shadow, not backdrop blur or rounded
clipping of client buffers. It uses a bounded CPU rasterization on cache miss;
the actual GLES presentation remains texture-based. Multi-window visual
validation and performance tuning on hardware are still required.


### Selective backdrop material policy

Backdrop blur is deliberately restrained and selective: use a gentle 8px Mica
hint for persistent chrome, approximately 12px Acrylic for floating shell
surfaces, and reserve stronger blur (up to 16px) for exceptional transient
surfaces. Keep saturation close to neutral and retain a sufficiently opaque
tint so labels, icons and previews remain legible. Never blur application
document content or the foreground controls rendered above a glass surface.
The default system policy caps requested blur at 18px; a surface may request a
smaller radius, while accessibility or performance policy can reduce it to
zero. Reduced transparency must use the opaque semantic fallback.

The shared window-surface contract now carries the canonical Mica
`backdrop_blur_px` and `saturation_percent` hints resolved from Human
Interfaces. The compositor suppresses these hints when reduced transparency is
active. Shadow opacity is treated as a multiplier over the semantic shadow
recipe, avoiding the accidental multiplication of the token alpha twice.

The desktop specification defines where blur belongs: floating shell surfaces,
Quick Settings, notifications, Snap Bar and compact menus. Ordinary application
document content is not blurred. Quick Settings is the first live compositor
integration: its output-local backdrop is captured and processed by the GLES
pipeline, then composed beneath a separate sharp foreground layer. The other
listed surfaces remain design targets until each has its own explicit
background/foreground composition boundary and a verified compositor pass;
the shared API material hints alone do not imply that those surfaces already
sample or blur the backdrop.


### Quick Settings Acrylic corner mask

The Quick Settings Acrylic pass applies a rounded-rectangle alpha mask in the
final vertical blur shader. The mask uses the same canonical
`RadiusRole::Panel` value as the panel surface (12 logical pixels in the
current token set), multiplied by the output scale. The panel rectangle and
radius are expressed in aspect-correct output coordinates, avoiding elliptical
corners on non-square displays. Only the backdrop texture is masked; the
separate surface border and foreground labels/controls remain sharp. The
processed texture is composed between the panel shadow and its plate/foreground
layers. A failed capture or processing pass selects the opaque fallback rather
than displaying a stale or unmasked texture.

## System typography contract

Typography follows the same ownership boundary as visual appearance, but uses
its own typed snapshot through
`aurea_desktop_api::appearance::typography`.

- Human Interfaces selects the system default font family and defines semantic
  typography roles.
- The appearance/settings service owns the user's persisted family preference,
  resolves it against the installed system font catalog and publishes the
  effective family.
- Applications consume `TypographyProvider` snapshots and subscribe to
  changes. They must not silently impose a private default family.
- `SystemDefault` means the current Human Interfaces default. An explicit
  family preference is accepted only after the system catalog resolves it to
  an installed family; applications never pass filesystem paths as preferences.
- Applications retain responsibility for semantic roles, point/pixel sizes,
  weight, line height, shaping, bidi behavior and layout. These are not a
  license to replace the selected family.
- A font-family change invalidates affected shaping, metrics and glyph caches.
  Each application applies the new snapshot coherently rather than mixing
  families within one frame.
- Terminal grid geometry remains cell-based, but its selected family must be
  the system-resolved family. The terminal may calculate cell metrics and
  handle glyph placement to preserve its grid; it may not silently switch to
  a private monospace family when the selected family is proportional.

The current provider/controller is an in-process contract only. Durable
settings storage, installed-font enumeration, catalog resolution and
cross-process publication remain implementation work. The curated bundled
manifest is not the complete installed-font catalog and must not be presented
as supporting every installed family until that catalog integration exists.
