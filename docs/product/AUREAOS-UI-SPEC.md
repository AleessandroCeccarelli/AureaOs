 
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — User Interface Specification

## 1. Purpose

This document describes the intended desktop experience and user interface direction for AureaOS.

The goal is to create a coherent, modern and approachable desktop environment that feels familiar to people who use Windows or macOS, while maintaining a distinct AureaOS identity.

This specification defines the intended user experience. It does not imply that the described interface or features are already implemented.

The visual system must remain consistent across the desktop shell, system settings, applications and other system surfaces.

## 2. Main Design Direction

AureaOS should be:

- Familiar in workflow and behavior.
- Clean, modern and readable.
- Calm and visually balanced.
- Efficient for everyday work.
- Consistent across system components.
- Accessible to users with different needs.
- Modular and adaptable as the system evolves.

The interface should avoid unnecessary complexity and decoration. Every visual element should have a clear purpose.

Familiar interaction patterns may be used where they improve usability, but AureaOS must not become a visual copy of another operating system.

The desktop's visual identity should be unmistakably AureaOS through its own wallpaper, brand mark, iconography and composition. The interface follows Windows 11 color continuity: neutral surfaces and graphite text, with blue reserved for interactive states. Brand artwork may retain its established identity colors. The desktop begins as an uncluttered canvas without default file or application icons.

## 3. Visual Language

AureaOS follows Windows 11 color continuity: neutral light and dark surfaces, graphite text, subtle neutral boundaries and a familiar blue accent for interactive states.

The design system is the source of truth for colors, semantic roles and theme values.

Canonical token location:

`Aurea-Design/design-system/tokens/index.css`

The light and dark themes must share the same semantic token structure. Components should use semantic design tokens rather than introducing independent color values.

### 3.1 Light Theme

The light theme should feel bright, calm and comfortable.

Its visual direction includes:

- Neutral light desktop backgrounds.
- White or near-white surfaces.
- Clear separation between windows, panels and the desktop.
- Dark, readable text.
- Blue primary actions and interactive states.
- Restrained secondary accents.

The interface should maintain sufficient contrast without relying on excessive borders or shadows.

### 3.2 Dark Theme

The dark theme should remain comfortable during extended use.

Its visual direction includes:

- Neutral charcoal desktop backgrounds.
- Dark neutral window and panel surfaces.
- Soft, readable foreground text.
- Consistent blue primary accents.
- Carefully balanced contrast.
- Limited use of bright surfaces.

The dark theme should not rely on pure black as its dominant background color.

### 3.3 Accent Colors

Blue is the primary interactive accent and must be used through semantic tokens. Gold or other brand colors may appear in the AureaOS mark and approved brand artwork only; they are not general interface accents. Accent colors must not replace semantic status colors or reduce readability.

### 3.4 Transparency and Effects

Transparency, blur and subtle shadows may be used to establish visual hierarchy and depth.

These effects must remain restrained and must never compromise:

- Text readability.
- Interface contrast.
- Performance.
- Accessibility.
- Consistency between themes.

The desktop must remain usable when transparency or visual effects are reduced or disabled.

Floating glass surfaces should use restrained neutral translucency. Keep text, icons and controls legible against both the wallpaper and open windows; fall back to opaque neutral surfaces when contrast or performance requires it.

## 4. Windows and Surfaces

Windows should be clear, consistent and predictable.

The intended visual characteristics include:

- Well-defined surfaces.
- Consistent corner radii.
- Subtle borders.
- Restrained shadows.
- Clear spacing and alignment.
- Readable typography.
- Consistent controls and interaction states.

Window behavior and appearance should be governed by shared Human Interfaces components wherever possible.

Applications should not introduce unrelated window styles without a clear functional reason.

## 5. Desktop Shell and Dock

The default desktop is an open, uncluttered canvas. Its main shell element is a full-width dock along the bottom edge, with a restrained neutral translucent surface. The Aurea mark at the left end opens the application launcher. The dock has three clear zones: launcher and workspaces on the left, running applications in the center, and system status and controls on the right.

The dock should provide access to applications and essential system functions without occupying unnecessary screen space.

### 5.1 Dock Behavior

The final dock spans the full usable screen width. It supports pinned and running applications, clear active indicators, pointer and keyboard access, and an adaptive visibility behavior:

- When the desktop has room, the full-width dock floats slightly above the lower edge.
- When open windows need that space, the dock becomes more compact in height and attaches to the bottom edge.
- Users may choose to keep it visible or hide it automatically to use the full desktop.
- In auto-hide mode, it reappears when the pointer reaches the bottom edge or when the user navigates to it with the keyboard.
- The dock must not cover window controls or important application content.

The middle area shows running applications with their icons and names. Hovering over a running application displays a small window preview and provides a route back to it.

The final dimensions, timing, and behavior must be validated through implementation and usability testing.

### 5.2 Launcher Entry Point

The AureaOS mark at the left end of the dock opens a keyboard-friendly application launcher.

The launcher is intended to provide a central entry point for:

- Installed applications.
- Quaero search.
- System settings.
- Files and folders.
- Recent items.
- System tools.
- Relevant system actions.

The launcher also provides session actions to switch user, log out, restart, and shut down.

### 5.3 System Status Area

The right side of the dock shows the clock, network connection, and audio status. The network indicator reflects the active connection type, such as Wi-Fi or Ethernet. Selecting the status area opens Quick Settings with supported controls for:

- Time and date.
- Network connectivity.
- Audio status.
- Bluetooth and airplane mode.
- Brightness when a controllable hardware interface is available.
- Screen recording, with a visible recording state and user-controlled stop action.
- Additional controls as AureaOS services become available.

Controls must reflect the capabilities actually available on the device. Unavailable hardware controls should not be presented as active.

## 6. Quick Settings

Quick Settings should provide convenient access to frequently used system controls.

The planned controls include:

- Volume and audio output.
- Display brightness.
- Wi-Fi and network connectivity.
- Bluetooth.
- Airplane mode.
- Screen recording status and a direct stop action while a recording is active, where the system recording service is available.
- A discoverable screenshot action and capture-source selection, where the capture service is available.
- Light and dark appearance.
- Accessibility options.
- Display configuration.
- Power-related actions.

Controls must reflect the capabilities actually available on the device.

For example, brightness controls should only be exposed when the system can manage the relevant display or backlight.

Quick Settings should use shared interface components and remain consistent with both system themes.

### 6.1 Screenshot and screen recording

The intended AureaOS capture workflow has distinct screenshot and recording actions. This is a product requirement, not evidence that the end-to-end capture workflow is implemented.

**Screenshot sources**
- Entire display, with an explicit display choice when multiple outputs are connected.
- Active window.
- A window selected by the user.
- A user-drawn rectangular area.

The capture overlay must support keyboard and pointer operation, clear cancellation, and a visible confirmation before saving when the destination or overwrite behavior is ambiguous. PNG is the initial planned screenshot format.

**Recording sources**
- One selected display or a supported display set.
- Active window or a window selected by the user.
- A user-selected area, when the capture service can maintain correct geometry during the session.

**Recording audio choices**
- No audio.
- System/output audio.
- Microphone.
- System audio and microphone.

System audio and microphone are separate sources with separate permission decisions. When both are recorded, the implementation should preserve separate tracks where the selected container supports them, with an optional mixed output considered as a user-facing choice.

The recording controls must expose start, pause/resume where supported, and stop. A persistent, unmistakable recording indicator remains visible for the entire active session, with a direct user-controlled stop action in Quick Settings. The indicator must not be hidden by ordinary windows or auto-hide behavior. Capture must stop or be safely suspended at the lock screen and must never capture secure authentication prompts.

Cursor inclusion, output destination, available formats and quality controls must reflect implemented capabilities. The interface must not display unsupported options as active controls.

## 7. Notifications

Notifications should communicate relevant information without unnecessarily interrupting the user.

The intended experience includes:

- Clear notification titles and descriptions.
- Readable surfaces and text.
- Consistent application identity.
- Appropriate grouping.
- Clear notification actions where supported.
- Predictable dismissal behavior.
- Accessible keyboard interaction.

Visual effects such as transparency and shadows may be used, but readability must always take priority.

Notifications should integrate with the system notification infrastructure rather than relying on unrelated application-specific implementations.

Desktop notifications appear along the left side in a restrained, liquid-glass inspired stack. They should be easy to scan, dismiss, and reach with a keyboard. The translucent surface must preserve contrast and support reduced-transparency settings.

## 8. Launcher and Quaero Search

The application launcher should provide a straightforward way to access applications and system functions.

Quaero is the planned system search service and should provide a unified search experience.

The intended search areas include:

- Installed applications.
- Files and folders.
- System settings.
- Relevant system actions.
- Other indexed content where supported.

Search results should be organized by relevance and category.

The launcher and Quaero should remain modular components. Their integration must not require applications or other system services to duplicate search functionality.

## 9. Keyboard Workflow

AureaOS prioritizes familiar, widely used Windows 11 keyboard conventions so that users can move to AureaOS without having to relearn everyday computer interactions. The Windows logo key is represented by **Super**.

The compatibility policy and authoritative shortcut catalogue are maintained in:

`docs/product/KEYBOARD-SHORTCUT-POLICY.md`

The catalogue distinguishes application shortcuts from global desktop shortcuts and records whether each desktop action is implemented or planned. A documented shortcut must never be presented as functional until its corresponding action and tests exist.

AureaOS should prefer established combinations over inventing new ones. Application-level shortcuts must normally be forwarded to the focused application; the compositor should only intercept combinations assigned to real desktop actions.

The system should provide a discoverable way to view and customize keyboard shortcuts. Keyboard navigation must remain available throughout the desktop experience.

## 10. Virtual Desktops

The design target is four virtual desktops by default. Users should be able to switch between them with a three-finger horizontal touchpad gesture or the Super + Ctrl + Left / Right shortcuts. The overview opened with Super + Tab is intended to show all four workspaces and their open windows. This section defines the intended experience; actual gesture and overview support must be tracked against the implementation.

Touchpad gestures must be configurable and must not prevent equivalent keyboard navigation.

## 11. Accessibility

Accessibility must be considered from the beginning of the design and implementation process.

The interface should support:

- Sufficient text and control contrast.
- Readable typography and scalable text.
- Visible keyboard focus indicators.
- Keyboard navigation.
- Screen-reader compatibility through suitable accessibility interfaces.
- Reduced-motion preferences.
- Alternatives to color-only communication.
- Clear and understandable error messages.

Visual effects and animations should never be required to understand the interface or complete an operation.

Accessibility behavior should be consistent across system components and applications.

## 12. Typography

Typography should prioritize readability, consistency and availability across supported environments.

The final AureaOS font family has not yet been selected.

Aurea Sans is a candidate name only and must not be treated as an approved or implemented font.

The typography system should define:

- Interface font roles.
- Heading and body text hierarchy.
- Control and label sizes.
- Monospaced text for terminal and code-related interfaces.
- Appropriate fallback fonts.

Font selection must consider licensing, language coverage, rendering quality and long-term maintenance.

All applications should use shared typography tokens where possible instead of defining unrelated font systems.

## 13. Motion and Interaction

Animations should communicate state changes and help users understand the interface.

Motion should be:

- Subtle.
- Consistent.
- Responsive.
- Short enough not to interrupt workflows.
- Compatible with reduced-motion preferences.

Virtual desktop switching uses a restrained horizontal motion cue in the direction of travel, with a restrained, low-alpha blue accent sweep over the newly active neutral desktop. The transition target is approximately 200 ms with eased timing; it must not use a large zoom, bounce, heavy blur or a long full-screen fade. The workspace number OSD remains visually above the transition.

Transitions should not introduce unnecessary delays or make the desktop feel slower.

Interactive elements must provide clear visual feedback for relevant states, including hover, focus, pressed, selected, disabled and error states.

## 14. Design System Integration

The AureaOS Human Interfaces project is responsible for shared design foundations and reusable interface components.

The design system should provide:

- Semantic color tokens.
- Light and dark theme definitions.
- Typography roles.
- Spacing and sizing conventions.
- Shared component behavior.
- Consistent interaction states.
- Accessibility guidelines.

Canonical design tokens are maintained in:

`Aurea-Design/design-system/tokens/`

The system should remain modular. Applications and shell components should reuse shared foundations rather than creating independent visual systems.

Changes to the design system should be reflected consistently across dependent components.

## 15. Implementation Principles

The user interface should be implemented incrementally.

Development priorities should include:

1. Establish the shared design tokens and theme foundations.
2. Define reusable Human Interfaces components.
3. Implement the basic desktop shell structure.
4. Establish window and application interaction patterns.
5. Integrate launcher and Quaero search.
6. Implement system status and Quick Settings.
7. Integrate notifications and accessibility services.
8. Validate behavior across different displays and hardware configurations.

The implementation should preserve separation between the shell, compositor, system services and applications.

The graphical experience must not depend on undocumented assumptions about hardware or system capabilities.

## 16. Final Design Principle

AureaOS should feel:

- Familiar without being derivative.
- Modern without unnecessary decoration.
- Calm without sacrificing clarity.
- Productive without overwhelming the user.
- Consistent without restricting application identity.
- Accessible without treating accessibility as an optional feature.

The final experience should express a recognizable AureaOS identity through coherent design decisions, reliable behavior and careful attention to everyday usability.
