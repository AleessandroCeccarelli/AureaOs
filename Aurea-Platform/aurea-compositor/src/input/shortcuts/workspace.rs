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

    // Manage the Snap group containing the focused window. These chords
    // deliberately use the full modifier set and do not consume app shortcuts.
    if modifiers.logo && modifiers.ctrl && modifiers.shift && !modifiers.alt {
        return match keysym {
            keysyms::KEY_g => Some(ShortcutAction::DissolveFocusedSnapGroup),
            keysyms::KEY_r => Some(ShortcutAction::RestoreFocusedSnapGroup),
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
mod tests {
    use super::*;
    use smithay::input::keyboard::keysyms;

    fn modifiers(logo: bool, ctrl: bool, alt: bool, shift: bool) -> ModifiersState {
        ModifiersState {
            logo,
            ctrl,
            alt,
            shift,
            ..ModifiersState::default()
        }
    }

    #[test]
    fn standalone_super_resolves_to_launcher() {
        let no_modifiers = modifiers(false, false, false, false);

        assert_eq!(
            resolve(keysyms::KEY_Super_L, no_modifiers),
            Some(ShortcutAction::ToggleLauncher)
        );
        assert_eq!(
            resolve(keysyms::KEY_Super_R, no_modifiers),
            Some(ShortcutAction::ToggleLauncher)
        );
    }

    #[test]
    fn super_tab_opens_overview_without_triggering_launcher() {
        assert_eq!(
            resolve(keysyms::KEY_Tab, modifiers(true, false, false, false)),
            Some(ShortcutAction::ShowOverview)
        );
    }

    #[test]
    fn super_z_opens_snap_layouts() {
        assert_eq!(
            resolve(keysyms::KEY_z, modifiers(true, false, false, false)),
            Some(ShortcutAction::ShowSnapLayouts)
        );
    }

    #[test]
    fn super_ctrl_arrows_switch_virtual_workspaces() {
        assert_eq!(
            resolve(keysyms::KEY_Left, modifiers(true, true, false, false)),
            Some(ShortcutAction::PreviousWorkspace)
        );
        assert_eq!(
            resolve(keysyms::KEY_Right, modifiers(true, true, false, false)),
            Some(ShortcutAction::NextWorkspace)
        );
    }

    #[test]
    fn modified_super_variants_do_not_resolve_to_launcher() {
        assert_eq!(
            resolve(keysyms::KEY_Super_L, modifiers(false, true, false, false)),
            None
        );
        assert_eq!(
            resolve(keysyms::KEY_Super_R, modifiers(false, false, true, false)),
            None
        );
    }

    #[test]
    fn snap_group_commands_require_super_ctrl_shift() {
        let chord = modifiers(true, true, false, true);
        assert_eq!(
            resolve(keysyms::KEY_g, chord),
            Some(ShortcutAction::DissolveFocusedSnapGroup)
        );
        assert_eq!(
            resolve(keysyms::KEY_r, chord),
            Some(ShortcutAction::RestoreFocusedSnapGroup)
        );
        assert_eq!(
            resolve(keysyms::KEY_g, modifiers(true, true, false, false)),
            None
        );
        assert_eq!(
            resolve(keysyms::KEY_r, modifiers(true, true, true, true)),
            None
        );
    }

    #[test]
    fn ordinary_application_shortcuts_are_not_intercepted() {
        assert_eq!(
            resolve(keysyms::KEY_c, modifiers(false, true, false, false)),
            None
        );
        assert_eq!(
            resolve(keysyms::KEY_v, modifiers(false, true, false, false)),
            None
        );
    }
}
