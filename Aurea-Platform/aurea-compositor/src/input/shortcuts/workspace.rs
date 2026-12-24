// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard bindings for virtual workspace navigation.

use smithay::input::keyboard::{ModifiersState, keysyms};

use super::action::ShortcutAction;

/// Resolves Super + Ctrl + arrow-key desktop navigation without consuming modified variants.
pub(super) fn resolve(keysym: u32, modifiers: ModifiersState) -> Option<ShortcutAction> {
    if keysym == keysyms::KEY_Escape
        && !modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::DismissPanel);
    }

    // Windows 11-style Snap Layouts shortcut. Keep other modified variants free.
    if keysym == keysyms::KEY_z
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ShowSnapLayouts);
    }

    // Windows 11 Task View equivalent. The standalone Super key is handled
    // on release by the keyboard input path, so chords never open the Launcher.
    if keysym == keysyms::KEY_Tab
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ShowOverview);
    }

    // Super+. opens the system Emoji picker without consuming ordinary period input.
    if keysym == 0x002e && modifiers.logo && !modifiers.ctrl && !modifiers.alt && !modifiers.shift {
        return Some(ShortcutAction::ToggleEmojiPicker);
    }

    // Windows 11 clipboard history. Plain Super+V only; Ctrl/Alt/Shift variants stay free.
    if keysym == keysyms::KEY_v
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ShowClipboardHistory);
    }

    // Windows 11 Quick Settings. The notification center remains on Super+N.
    if keysym == keysyms::KEY_a
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ToggleQuickSettings);
    }

    // Windows 11 File Explorer equivalent: Fides.
    if keysym == keysyms::KEY_e
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenFides);
    }

    // Windows 11 Run dialog. The Shell owns command resolution and validation.
    if keysym == keysyms::KEY_r
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenRunDialog);
    }

    // Windows 11 Settings.
    if keysym == keysyms::KEY_i
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenSystemSettings);
    }

    // Windows 11 audio output settings.
    if keysym == keysyms::KEY_v
        && modifiers.logo
        && modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenSoundSettings);
    }

    // Windows 11 Accessibility settings.
    if keysym == keysyms::KEY_u
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenAccessibilitySettings);
    }

    // Windows 11 display projection shortcut opens AureaOS display controls.
    if keysym == keysyms::KEY_p
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::OpenDisplaySettings);
    }

    // Windows 11 upper/lower window snapping.
    if modifiers.logo && modifiers.alt && !modifiers.ctrl && !modifiers.shift {
        return match keysym {
            keysyms::KEY_Up => Some(ShortcutAction::SnapActiveWindowTop),
            keysyms::KEY_Down => Some(ShortcutAction::SnapActiveWindowBottom),
            _ => return None,
        };
    }

    // Windows 11 restore minimized windows (Win+Shift+M).
    // Keep this non-arrow chord ahead of the generic Win+Shift navigation branch.
    if keysym == keysyms::KEY_m
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && modifiers.shift
    {
        return Some(ShortcutAction::RestoreMinimizedWindows);
    }

    // Windows 11 move the active window to the adjacent monitor.
    if modifiers.logo && !modifiers.ctrl && !modifiers.alt && modifiers.shift {
        return match keysym {
            keysyms::KEY_Left => Some(ShortcutAction::MoveActiveWindowToPreviousOutput),
            keysyms::KEY_Right => Some(ShortcutAction::MoveActiveWindowToNextOutput),
            keysyms::KEY_Up => Some(ShortcutAction::MaximizeActiveWindowVertically),
            keysyms::KEY_Down => Some(ShortcutAction::RestoreActiveWindowVerticalGeometry),
            _ => None,
        };
    }

    // Windows 11 window snapping and maximize/minimize controls.
    if modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
        && matches!(
            keysym,
            keysyms::KEY_Left | keysyms::KEY_Right | keysyms::KEY_Up | keysyms::KEY_Down
        )
    {
        return match keysym {
            keysyms::KEY_Left => Some(ShortcutAction::SnapActiveWindowLeft),
            keysyms::KEY_Right => Some(ShortcutAction::SnapActiveWindowRight),
            keysyms::KEY_Up => Some(ShortcutAction::MaximizeActiveWindow),
            keysyms::KEY_Down => Some(ShortcutAction::MinimizeOrRestoreActiveWindow),
            _ => unreachable!("the key was checked above"),
        };
    }

    // Windows 11 Show Desktop.
    if keysym == keysyms::KEY_d
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ToggleShowDesktop);
    }

    // Windows 11 minimize all windows except the active window.
    if keysym == keysyms::KEY_Home
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::MinimizeOtherWindows);
    }

    // Windows 11 minimize all windows.
    if keysym == keysyms::KEY_m
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::MinimizeAllWindows);
    }

    // Windows 11 notification center. Plain Super+N only.
    if keysym == keysyms::KEY_n
        && modifiers.logo
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ToggleNotificationCenter);
    }

    // Standalone Super is resolved on key release by the keyboard input path.
    // The initial key-down is held pending so modified chords remain available.
    if matches!(keysym, keysyms::KEY_Super_L | keysyms::KEY_Super_R)
        && !modifiers.ctrl
        && !modifiers.alt
        && !modifiers.shift
    {
        return Some(ShortcutAction::ToggleLauncher);
    }

    if modifiers.logo && modifiers.ctrl && modifiers.shift && !modifiers.alt {
        return match keysym {
            keysyms::KEY_Left => Some(ShortcutAction::MoveActiveWindowToPreviousWorkspace),
            keysyms::KEY_Right => Some(ShortcutAction::MoveActiveWindowToNextWorkspace),
            _ => None,
        };
    }

    if !modifiers.logo || !modifiers.ctrl || modifiers.alt || modifiers.shift {
        return None;
    }

    match keysym {
        keysyms::KEY_Left => Some(ShortcutAction::PreviousWorkspace),
        keysyms::KEY_Right => Some(ShortcutAction::NextWorkspace),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/shortcuts/workspace_tests.rs"]
mod tests;
