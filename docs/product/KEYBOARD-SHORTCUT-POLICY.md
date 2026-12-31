<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Keyboard Shortcut Compatibility Policy

## Purpose

AureaOS adopts familiar, widely used keyboard shortcuts to make the transition from Windows straightforward. The goal is to accompany users in habits they have already learned, not to make them relearn everyday computer interactions.

For common desktop and application actions, AureaOS prefers established Windows 11 conventions over inventing new key combinations. These conventions are familiar, extensively used, and documented by Microsoft. AureaOS keeps its own identity through its design and implementation, not by changing shortcuts without a usability reason.

This is a compatibility and product policy. A shortcut listed here is not automatically evidence that its action is already implemented. Runtime support is tracked explicitly below and must only be marked implemented after the corresponding behavior and tests exist.

## Key terminology

- **Super** is the system modifier corresponding to the Windows logo key on a typical PC keyboard.
- **Application shortcuts** are delivered to the focused application. The compositor must not intercept them unnecessarily.
- **Desktop shortcuts** are handled by AureaOS and must invoke a real, available system action.
- Shortcut labels in the interface should use the user's keyboard layout and familiar key names.

## Everyday application shortcuts

These are common conventions expected to work consistently in compatible applications. They are application-level shortcuts, not global compositor bindings.

| Shortcut | Expected action |
|---|---|
| Ctrl + A | Select all |
| Ctrl + C | Copy |
| Ctrl + X | Cut |
| Ctrl + V | Paste |
| Ctrl + Z | Undo |
| Ctrl + Y | Redo |
| Ctrl + S | Save |
| Ctrl + N | New document or window, where applicable |
| Ctrl + O | Open, where applicable |
| Ctrl + P | Print, where applicable |
| Ctrl + F | Find or search within the current application |
| Ctrl + W | Close the current tab or document; application behavior may vary |
| Ctrl + T | Open a new tab, where the application supports tabs |
| Ctrl + Tab | Move to the next tab, where supported |
| Ctrl + Shift + Tab | Move to the previous tab, where supported |
| F1 | Help, where provided |
| F5 | Refresh or reload, where appropriate |
| Esc | Cancel or dismiss the current operation or dialog |

Applications may add context-specific shortcuts, but should preserve these familiar meanings wherever the action exists. An application must not claim support for an action it does not provide.

## Everyday desktop shortcuts

These are the preferred AureaOS system-wide defaults. The Windows logo key is represented as Super.

| Shortcut | Expected action | Runtime status |
|---|---|---|
| Super | Toggle the AureaOS Launcher on standalone key release | Implemented |
| Alt + Tab | Switch between open applications/windows | Planned |
| Shift + Alt + Tab | Switch backwards between applications/windows | Planned |
| Alt + F4 | Close the active window | Planned |
| Super + D | Show the desktop; press again to restore windows | Planned |
| Super + E | Open Fides file manager | Planned |
| Super + I | Open AureaOS Settings | Planned |
| Super + L | Lock the current session | Planned |
| Super + S | Open Quaero search | Planned |
| Super + Tab | Open the desktop/window overview | Implemented foundation; full UI validation pending |
| Super + Up | Maximize the active window | Planned |
| Super + Down | Restore or minimize the active window | Planned |
| Super + Left | Snap the active window to the left | Planned |
| Super + Right | Snap the active window to the right | Planned |
| Super + Z | Open Snap Layouts | Initial picker presentation |
| Super + Ctrl + Left | Switch to the previous virtual desktop | Implemented |
| Super + Ctrl + Right | Switch to the next virtual desktop | Implemented (four-workspace model) |
| Super + . | Toggle the system Emoji Picker | Implemented foundation; complete accessibility and hardware validation pending |
| Ctrl + Alt + T | Open the terminal, when installed and enabled | Planned |

"Planned" means the shortcut is part of the compatibility target, but must not be advertised as working until its action is implemented and tested. "Implemented" means the compositor currently resolves the binding; end-to-end behavior must still be covered by the relevant integration tests.

## File manager conventions

Fides should preserve familiar file-management shortcuts where the corresponding operation exists:

| Shortcut | Expected action |
|---|---|
| Ctrl + N | Open a new window |
| Ctrl + T | Open a new tab |
| Ctrl + W | Close the current tab or window |
| Ctrl + Shift + N | Create a new folder |
| F2 | Rename the selected item |
| F3 or Ctrl + F | Search files and folders |
| F5 | Refresh the current view |
| Alt + Left | Go back |
| Alt + Right | Go forward |
| Alt + Up | Go to the parent folder |
| Delete | Move the selected item to Trash |
| Shift + Delete | Permanently delete, with an appropriate confirmation |
| Space | Quick Look: preview the selected item; Space or Esc closes it; arrows step through the selection ([Quick Look](../architecture/AUREA-QUICK-LOOK.md)). Not triggered while a text field has the keyboard |

These bindings belong to Fides and must not be intercepted as global desktop shortcuts.

### Virtual desktop compatibility still to implement

The current compositor exposes a fixed set of four workspaces. The following Windows desktop-management shortcuts are therefore not published as active bindings yet:

| Shortcut | Expected action | Dependency |
|---|---|---|
| Super + Ctrl + D | Create a new virtual desktop and switch to it | Dynamic workspace lifecycle |
| Super + Ctrl + F4 | Close the current virtual desktop and move its windows safely | Dynamic workspace lifecycle and window reassignment |
| Super + Ctrl + Left / Right | Move to the adjacent virtual desktop | Must navigate the current dynamic workspace list rather than wrap over a compile-time constant |
| Super + Shift + Left / Right | Move the active window to the adjacent virtual desktop | Dynamic workspace lifecycle and window reassignment |

Dynamic workspace lifecycle design requirements:

1. Each workspace receives a stable, compositor-owned identifier. Its display position is derived from the ordered workspace collection and is never used as persistent identity.
2. The collection has a documented minimum and maximum. The initial session starts with four workspaces; creation must fail cleanly at the maximum and deletion must never remove the final workspace.
3. Creating a workspace appends a fresh identity with default per-workspace state, then activates it. Existing workspaces and their state remain unchanged.
4. Deleting the active workspace first chooses a deterministic survivor (the previous workspace when available, otherwise the next), transfers all managed windows to that survivor, and only then removes the workspace record. Window focus, stacking, minimized state, Snap groups, tab groups and Show Desktop restore state must be reconciled in the same operation.
5. Deleting an inactive workspace must not change the active workspace identity. If it precedes the active workspace in display order, only the derived display position changes.
6. Per-workspace tiling, wallpaper, desktop items and selection state must be keyed by stable workspace identity. Removing a workspace removes only its own state; it must not shift or overwrite another workspace's settings.
7. Persistence must use a versioned format and migrate the existing four-workspace configuration without losing wallpaper preferences. Invalid or partially written data must not replace a valid configuration.
8. Navigation and window-transfer shortcuts operate on the ordered collection. At either edge, navigation does not wrap unless that behavior is explicitly selected as the product policy.
9. Workspace lifecycle changes are atomic from the compositor's point of view: render snapshots, focus, pointer focus, output frames and Shell notifications must observe either the state before or the state after the change, never an intermediate state.

The migration order is: introduce the stable workspace identity and ordered registry in the window manager; migrate compositor per-workspace state and desktop wallpaper ownership; migrate Shell and settings view models; migrate persistence; only then publish create/close actions and bind Super + Ctrl + D / Super + Ctrl + F4. Until that sequence is complete, the four-workspace runtime remains unchanged and those two shortcuts stay unavailable.

Dynamic workspaces must be introduced as a compositor-owned model, not by changing only the workspace count constant. The current fixed-size dependencies include per-workspace tiling configuration, desktop item managers and selections, wallpaper managers, wallpaper settings and their persisted four-entry format. All of these must migrate to a consistent dynamic representation before workspace creation or deletion is exposed to users. Removing a workspace must define a deterministic destination for its windows and preserve wallpaper, tiling, desktop-item and selection state for the remaining workspaces.

## Accessibility and input

AureaOS should provide keyboard access to all essential desktop functions and a discoverable shortcut reference in system settings. Accessibility shortcuts should be introduced alongside the corresponding accessibility services, with clear feedback and safe ways to cancel or disable them.

## Compatibility rules

1. Prefer established Windows 11 shortcuts for common actions.
2. Do not invent alternate combinations merely to make AureaOS different.
3. Do not reserve application-level shortcuts globally unless a desktop-level action genuinely requires it.
4. Do not intercept a shortcut when the corresponding system action is unavailable.
5. Avoid collisions between desktop shortcuts, application shortcuts, keyboard layouts, and accessibility features.
6. Keep shortcuts consistent across AureaOS applications.
7. Any intentional deviation must have a documented usability or accessibility reason.
8. A shortcut becomes "Implemented" only after its action and tests are present.

## Runtime architecture rules

The compositor keeps shortcut handling separated into small, single-purpose modules:

- `input/shortcuts/action.rs` defines semantic desktop actions without executing them.
- `input/shortcuts/workspace.rs` owns only workspace-navigation bindings.
- `input/shortcuts/mod.rs` is the registry/resolution entry point and delegates to the relevant shortcut family.
- `compositor/keyboard.rs` owns keyboard setup, event filtering, focus and forwarding to Wayland clients.
- `compositor/keyboard_shortcuts.rs` coordinates execution of resolved desktop actions.

New shortcut families must be added in their own module when they introduce real behavior. Do not create placeholder bindings for unavailable services, and do not put application shortcuts in the global registry. Keep the product policy here as the canonical compatibility reference; runtime modules implement only the subset that is genuinely available.

A shortcut family must have focused resolver tests for its accepted modifiers, rejected combinations and key mapping. Action execution must be tested at the compositor/service boundary before its runtime status is promoted to fully implemented.

## User shortcut settings and persistence

The global shortcut catalogue is shared by the Shell and compositor through one session controller. User edits are validated against the live catalogue before they become active. Custom bindings and disabled configurable shortcuts are stored per user in:

- `$XDG_CONFIG_HOME/aureaos/keyboard-shortcuts.conf`, when `XDG_CONFIG_HOME` is set;
- otherwise `~/.config/aureaos/keyboard-shortcuts.conf`.

The versioned file stores stable shortcut IDs, keysyms and modifier flags. Writes use a same-directory temporary file, restrictive file permissions and atomic replacement. Catalogue refreshes preserve saved entries for IDs that are not currently published, so a temporary removal does not silently erase a user's preference. A failed or invalid store is not overwritten; edits fail rather than claiming they were saved. This persistence implementation is in the shared keyboard shortcut settings controller. The graphical shortcut editor is now connected to the live catalogue: users can select the Layout and Scorciatoie tabs, capture a replacement chord, disable eligible bindings and restore defaults. The capture path handles modifier keys and Escape cancellation, rejects conflicts, and reports persistence failures. End-to-end verification across session restart and physical keyboards remains pending.

## Out of scope

AureaOS does not adopt shortcuts for Microsoft-only applications or Windows-specific products and services that are not part of the AureaOS product plan. Examples include Copilot, Xbox Game Bar, Windows Mixed Reality, Microsoft 365-specific commands, and Windows-only diagnostic or management tools.

## Reference sources

The compatibility baseline is informed by Microsoft's published documentation:

- [Microsoft Support — Windows keyboard shortcuts](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows)
- [Microsoft Support — Windows keyboard tips and tricks](https://support.microsoft.com/en-us/windows/hardware/input-devices/windows-keyboard-tips-and-tricks)

These sources are references for common interaction conventions, not a requirement to reproduce Windows internals or Microsoft-specific features.
