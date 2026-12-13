<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Window Chrome Specification

**Status:** Design specification
**Primary usability reference:** Familiar Windows desktop conventions, with a Windows 11/12-inspired visual direction

## Shared structure

First-party windows provide:
- Clear application identity and window title.
- Predictable title-bar placement.
- Standard minimize, maximize/restore and close controls.
- Consistent control order, size, hit targets and accessible names.
- A stable relationship between title bar and application menus.

Do not move, rename or redesign standard controls independently in each application. Users must recognize them immediately.

## Visual treatment

Use the shared window surface, border, radius and shadow tokens. The title bar should be visually integrated with the application window, with restrained tonal separation from content. Avoid heavy gradients, thick borders and excessive glass effects. Blur is reserved for floating system surfaces, not ordinary application content.

## Control behavior

- **Minimize:** hides the window while keeping the application represented in the dock's running-app area.
- **Maximize:** fills the available work area without covering reserved system surfaces.
- **Restore:** returns to the previous window geometry.
- **Close:** sends the standard XDG close request; the application remains responsible for protecting unsaved work through its normal confirmation/save flow.

Maximize and restore use one control with a clear state. Hover, pressed, focused and disabled states are consistent across applications. Close must remain visually distinguishable without using alarming styling during ordinary use.

## Title and menu relationship

The title identifies the current application and, where relevant, the active document or location. The shared application menu follows the canonical categories and order in `APP-DESIGN-GUIDELINES.md`.

Window controls must not overlap title text or menu items at supported display scales.

## Themes and accessibility

Use shared semantic tokens. Keep title and controls legible in light and dark themes. Provide keyboard alternatives, visible focus and accessible names. Respect reduced motion and reduced transparency.

## Implementation boundary

This document defines visual and interaction expectations. Window movement, focus, decoration ownership, resizing, snapping and presentation belong to compositor and shell, not CSS or application-specific imitation.


## AureaOS shared caption controls

The shared caption control order, from left to right, is **Close, Minimize, Maximize/Restore**, aligned to the top-left edge. Use the retained Microsoft Fluent UI System Icons through the Human Interfaces semantic catalog:

- `window-minimize` → Fluent `Subtract` (regular/filled).
- `window-maximize` → Fluent `Maximize` (regular/filled).
- `window-restore` → Fluent `Window` (regular/filled).
- `window-close` → Fluent `Dismiss` (regular/filled).

Minimize keeps the Wayland toplevel alive and hides it from the visible scene; the Dock must retain a running-app entry that restores it. Maximize uses the containing output's logical work area and stores the previous geometry; Restore reapplies that geometry. Close sends `xdg_toplevel.close` and does not forcibly destroy client state.

The Human Interfaces symbol catalog exposes these semantic names. The compositor state/API foundation is implemented, including XDG maximize/minimize request handling. `aurea-desktop-api::window_chrome` is the canonical source for control order, 46-logical-pixel hit targets, 36-logical-pixel caption height and hit-test geometry. The compositor consumes this contract for drawing, pointer activation and draggable title-bar space. The title-bar artwork now changes between Maximize and Restore using the compositor's actual window state. Pointer hover feedback now uses the same canonical API hit geometry as click activation and the shared theme's subtle accent surface. Pressed/focused feedback remains implementation work. The Dock running-app model now supports atomic authoritative snapshots, stale-window removal, duplicate-ID rejection and minimized-state updates; the compositor-to-Shell snapshot transport and click-to-restore action are still pending. Do not mark the complete caption UI or Dock integration as finished until those are connected.


## Window menus and cross-application consistency

Window menus are not a separate visual or behavioral system. Their command rows
must use the shared menu item anatomy, semantic icons, labels, keyboard
navigation, surface tokens and interaction states defined in
`MENUS.md`. The same command identity and wording must be used wherever a
window action appears (caption, application menu, Dock context menu or Window
menu); do not create competing labels or duplicate implementations.

The compositor owns caption geometry and window actions. Human Interfaces owns
shared menu presentation and localization. Applications request supported
window actions through the public Desktop API and must not draw private
caption controls or reinterpret system commands.
