<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Windows 11 keyboard shortcut compatibility

This document defines AureaOS desktop-level keyboard behavior using the
Microsoft Windows 11 defaults as a compatibility reference. It is not a claim
that every Windows feature or application shortcut is implemented.

## Input policy

- The physical Windows-logo key is named **Super** by Wayland/XKB.
- A standalone Super tap toggles the AureaOS Launcher.
- Super is also a modifier. The Launcher must not open when Super participates
  in a chord.
- Standalone Super is therefore recognized on key release, provided no other
  key was pressed while it was held.
- Recognized compositor shortcuts consume their matching press and release
  events. Unrecognized combinations are forwarded to the focused Wayland
  application.
- Application editing shortcuts (Ctrl+C, Ctrl+V, Ctrl+Z, Alt+F4 where owned by
  the client, and similar) are not reimplemented by the compositor.

## Implemented desktop shortcuts

| Shortcut | AureaOS action | Windows 11 reference |
|---|---|---|
| Super (tap/release) | Toggle Launcher | Start menu |
| Super + Tab | Desktop/window Overview | Task View |
| Super + Ctrl + Left / Right | Previous / next virtual workspace | Switch virtual desktop |
| Super + Ctrl + Shift + Left / Right | Move active window to previous / next virtual desktop | Windows 11 convention |
| Super + Z | Open Snap Layouts, when Snap is enabled | Snap layouts |
| Super + Ctrl + Up | Overview | AureaOS extension |
| Super + Ctrl + Down | App Exposé | AureaOS extension |
| Super + Ctrl + Alt + Left / Right | Decrease / increase tiling master ratio | AureaOS extension |
| Super + Ctrl + Alt + Up | Toggle tiling split axis | AureaOS extension |
| Super + Ctrl + Alt + Down | Reset tiling master ratio | AureaOS extension |
| Super + . | Toggle the system Emoji Picker | AureaOS extension; source-level picker and trusted text-insertion path present, full accessibility polish remains open |
| Escape | Dismiss active compositor panel | Common dialog dismissal |

## Shared application shortcuts\n\nEvery native AureaOS application uses the same Windows-compatible command map.\nThe owning application enables a command only when it supports that operation.\n\n| Shortcut | Standard action |\n|---|---|\n| Ctrl + N | New document or window, according to the application |\n| Ctrl + O | Open |\n| Ctrl + S | Save |\n| Ctrl + P | Print |\n| Ctrl + W | Close current document or tab |\n| Ctrl + Z / Ctrl + Y | Undo / Redo |\n| Ctrl + X / C / V | Cut / Copy / Paste |\n| Ctrl + A | Select all |\n| Ctrl + F | Find |\n\nTerminal-specific combinations follow the Windows Terminal convention where\nneeded to preserve shell input (for example Ctrl + Shift + C/V for copy/paste);\nthey are scoped to the Terminal and never redefine shared application commands.\n\n## Compatibility targets not yet implemented

These Windows shortcuts are useful targets, but must not be advertised as
working until the corresponding AureaOS action and end-to-end behavior exist:

| Windows 11 shortcut | Expected behavior | AureaOS status |
|---|---|---|
| Super + Ctrl + D | Create a virtual desktop | Not implemented; workspace count is currently fixed |
| Super + Ctrl + F4 | Close current virtual desktop | Not implemented |
| Super + Left / Right | Snap active window to half-screen | Not implemented as a keyboard action |
| Super + Up / Down | Maximize / minimize active window | Not implemented as a keyboard action |
| Super + D | Show / hide desktop | Not implemented |
| Super + E | Open file manager | No first-party file manager launch action yet |
| Super + I | Open Settings | No global Settings launch shortcut yet |
| Super + L | Lock session | No lock-screen action yet |
| Super + Shift + Left / Right | Move window to adjacent monitor | Not implemented as a keyboard action |
| Super + V | Clipboard history | Clipboard-history UI not implemented |
| Super + Shift + S | Screen capture UI | Not bound as a global shortcut |
| Super + A | Quick Settings | Quick Settings panel not implemented |
| Super + N | Notification center and calendar | Notification/calendar surface not implemented |
| Super + S | Search | Launcher search is presentational; global search action not wired |
| Super + M | Minimize all windows | Not implemented |
| Super + Home | Minimize all windows except the active one | Not implemented |
| Super + Shift + M | Restore minimized windows | Not implemented |
| Super + P | Display projection settings | Display projection UI not implemented |
| Super + K | Cast/connect to a wireless display | Wireless display workflow not implemented |
| Super + Space | Switch input language/layout | Keyboard layout service exists; global cycling shortcut not bound |

| Super + 0–9 | Activate Dock-pinned application by position | Dock app activation by numeric shortcut not implemented |
| Super + T | Focus/cycle Dock applications | Dock keyboard focus/cycling not implemented |
| Super + Shift + Up | Stretch active window vertically | Not implemented as a keyboard action |
| Super + Alt + Up / Down | Snap active window to top / bottom half | Not implemented as a keyboard action |

## Design and implementation constraints

- Keep the standalone Super behavior compatible with Super chords; never fire
  Launcher on the initial key-down.
- Prefer the Windows 11 combination when the matching AureaOS feature exists.
- Do not bind a shortcut to a placeholder action or silently consume it when
  its service is unavailable.
- Keep shortcut resolution separate from action execution and keep app-owned
  shortcuts on the Wayland client path.
- Add resolver and input-sequence tests for every new binding, including
  press/release consumption and modifier-order permutations.
