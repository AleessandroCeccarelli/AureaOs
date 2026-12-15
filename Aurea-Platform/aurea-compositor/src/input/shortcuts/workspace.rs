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

    // Super+Ctrl+Alt adjusts the active workspace layout without changing
    // the current desktop or stealing ordinary application shortcuts.
    if modifiers.logo && modifiers.ctrl && modifiers.alt && !modifiers.shift {
        return match keysym {
            keysyms::KEY_Left => Some(ShortcutAction::DecreaseTilingMasterRatio),
            keysyms::KEY_Right => Some(ShortcutAction::IncreaseTilingMasterRatio),
            keysyms::KEY_Up => Some(ShortcutAction::ToggleTilingSplitAxis),
            keysyms::KEY_Down => Some(ShortcutAction::ResetTilingMasterRatio),
            _ => None,
        };
    }

    if !modifiers.logo || !modifiers.ctrl || modifiers.alt || modifiers.shift {
        return None;
    }

    match keysym {
        keysyms::KEY_Left => Some(ShortcutAction::PreviousWorkspace),
        keysyms::KEY_Right => Some(ShortcutAction::NextWorkspace),
        keysyms::KEY_Up => Some(ShortcutAction::ShowOverview),
        keysyms::KEY_Down => Some(ShortcutAction::ShowAppExpose),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/shortcuts/workspace_tests.rs"]
mod tests;
