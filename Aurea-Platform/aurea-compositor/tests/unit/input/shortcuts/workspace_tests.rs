// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/shortcuts/workspace.rs.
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

#[test]
fn non_windows_custom_tiling_chords_are_not_reserved_by_the_compositor() {
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, true, true, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, true, false, false)),
        None
    );
}

#[test]
fn windows_shortcut_for_moving_window_between_desktops_is_preserved() {
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, true, false, true)),
        Some(ShortcutAction::MoveActiveWindowToPreviousWorkspace)
    );
    assert_eq!(
        resolve(keysyms::KEY_Right, modifiers(true, true, false, true)),
        Some(ShortcutAction::MoveActiveWindowToNextWorkspace)
    );
}

#[test]
fn super_v_opens_clipboard_history_and_modified_variants_stay_free() {
    assert_eq!(
        resolve(keysyms::KEY_v, modifiers(true, false, false, false)),
        Some(ShortcutAction::ShowClipboardHistory)
    );
    assert_eq!(
        resolve(keysyms::KEY_v, modifiers(false, true, false, false)),
        None
    );
    // Win+Ctrl+V is the Windows 11 sound-output settings shortcut.
    assert_eq!(
        resolve(keysyms::KEY_v, modifiers(true, true, false, false)),
        Some(ShortcutAction::OpenSoundSettings)
    );
    assert_eq!(
        resolve(keysyms::KEY_v, modifiers(true, false, false, true)),
        None
    );
}

#[test]
fn super_n_toggles_the_notification_center_and_modified_variants_stay_free() {
    assert_eq!(
        resolve(keysyms::KEY_n, modifiers(true, false, false, false)),
        Some(ShortcutAction::ToggleNotificationCenter)
    );
    assert_eq!(
        resolve(keysyms::KEY_n, modifiers(false, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_n, modifiers(true, true, false, false)),
        None
    );
}

#[test]
fn super_a_opens_quick_settings() {
    assert_eq!(
        resolve(keysyms::KEY_a, modifiers(true, false, false, false)),
        Some(ShortcutAction::ToggleQuickSettings)
    );
}

#[test]
fn win_e_requests_the_fides_file_manager() {
    assert_eq!(
        resolve(keysyms::KEY_e, modifiers(true, false, false, false)),
        Some(ShortcutAction::OpenFides)
    );
    assert_eq!(
        resolve(keysyms::KEY_e, modifiers(false, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_e, modifiers(true, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_e, modifiers(true, false, true, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_e, modifiers(true, false, false, true)),
        None
    );
}

#[test]
fn super_i_opens_system_settings() {
    assert_eq!(
        resolve(keysyms::KEY_i, modifiers(true, false, false, false)),
        Some(ShortcutAction::OpenSystemSettings)
    );
}

#[test]
fn quick_settings_and_settings_shortcuts_do_not_consume_modified_variants() {
    for keysym in [keysyms::KEY_a, keysyms::KEY_i] {
        assert_eq!(resolve(keysym, modifiers(false, true, false, false)), None);
        assert_eq!(resolve(keysym, modifiers(true, true, false, false)), None);
        assert_eq!(resolve(keysym, modifiers(true, false, true, false)), None);
        assert_eq!(resolve(keysym, modifiers(true, false, false, true)), None);
    }
}

#[test]
fn windows_settings_shortcuts_open_the_matching_system_pages() {
    assert_eq!(
        resolve(keysyms::KEY_v, modifiers(true, true, false, false)),
        Some(ShortcutAction::OpenSoundSettings)
    );
    assert_eq!(
        resolve(keysyms::KEY_u, modifiers(true, false, false, false)),
        Some(ShortcutAction::OpenAccessibilitySettings)
    );
    assert_eq!(
        resolve(keysyms::KEY_p, modifiers(true, false, false, false)),
        Some(ShortcutAction::OpenDisplaySettings)
    );
}

#[test]
fn windows_settings_shortcuts_leave_other_modifier_combinations_to_apps() {
    for (keysym, mods) in [
        (keysyms::KEY_v, modifiers(true, true, true, false)),
        (keysyms::KEY_u, modifiers(true, true, false, false)),
        (keysyms::KEY_p, modifiers(true, false, false, true)),
    ] {
        assert_eq!(resolve(keysym, mods), None);
    }
}

#[test]
fn win_m_minimizes_all_and_win_shift_m_restores_minimized_windows() {
    assert_eq!(
        resolve(keysyms::KEY_m, modifiers(true, false, false, false)),
        Some(ShortcutAction::MinimizeAllWindows)
    );
    assert_eq!(
        resolve(keysyms::KEY_m, modifiers(true, false, false, true)),
        Some(ShortcutAction::RestoreMinimizedWindows)
    );
}

#[test]
fn minimize_restore_shortcuts_do_not_consume_modified_variants() {
    assert_eq!(
        resolve(keysyms::KEY_m, modifiers(true, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_m, modifiers(true, false, true, false)),
        None
    );
}

#[test]
fn win_d_toggles_show_desktop_and_win_home_minimizes_other_windows() {
    assert_eq!(
        resolve(keysyms::KEY_d, modifiers(true, false, false, false)),
        Some(ShortcutAction::ToggleShowDesktop)
    );
    assert_eq!(
        resolve(keysyms::KEY_Home, modifiers(true, false, false, false)),
        Some(ShortcutAction::MinimizeOtherWindows)
    );
}

#[test]
fn show_desktop_and_minimize_other_shortcuts_leave_modified_variants_free() {
    for keysym in [keysyms::KEY_d, keysyms::KEY_Home] {
        assert_eq!(resolve(keysym, modifiers(true, true, false, false)), None);
        assert_eq!(resolve(keysym, modifiers(true, false, true, false)), None);
        assert_eq!(resolve(keysym, modifiers(true, false, false, true)), None);
    }
}

#[test]
fn win_arrow_shortcuts_snap_maximize_and_minimize_restore() {
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, false, false, false)),
        Some(ShortcutAction::SnapActiveWindowLeft)
    );
    assert_eq!(
        resolve(keysyms::KEY_Right, modifiers(true, false, false, false)),
        Some(ShortcutAction::SnapActiveWindowRight)
    );
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, false, false, false)),
        Some(ShortcutAction::MaximizeActiveWindow)
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, false, false, false)),
        Some(ShortcutAction::MinimizeOrRestoreActiveWindow)
    );
}

#[test]
fn win_arrow_modified_variants_remain_available() {
    // Win+Ctrl+Left/Right navigate virtual desktops; Up/Down remain free.
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, true, false, false)),
        Some(ShortcutAction::PreviousWorkspace)
    );
    assert_eq!(
        resolve(keysyms::KEY_Right, modifiers(true, true, false, false)),
        Some(ShortcutAction::NextWorkspace)
    );
    for keysym in [keysyms::KEY_Up, keysyms::KEY_Down] {
        assert_eq!(resolve(keysym, modifiers(true, true, false, false)), None);
    }
    for keysym in [
        keysyms::KEY_Left,
        keysyms::KEY_Right,
        keysyms::KEY_Up,
        keysyms::KEY_Down,
    ] {
        assert_eq!(resolve(keysym, modifiers(true, false, true, false)), None);
        if !matches!(keysym, keysyms::KEY_Left | keysyms::KEY_Right) {
            assert_eq!(resolve(keysym, modifiers(true, false, false, true)), None);
        }
    }
}

#[test]
fn win_alt_up_down_snap_windows_to_vertical_halves() {
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, false, true, false)),
        Some(ShortcutAction::SnapActiveWindowTop)
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, false, true, false)),
        Some(ShortcutAction::SnapActiveWindowBottom)
    );
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, true, true, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, false, true, true)),
        None
    );
}

#[test]
fn win_shift_left_right_moves_window_between_outputs() {
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, false, false, true)),
        Some(ShortcutAction::MoveActiveWindowToPreviousOutput)
    );
    assert_eq!(
        resolve(keysyms::KEY_Right, modifiers(true, false, false, true)),
        Some(ShortcutAction::MoveActiveWindowToNextOutput)
    );
}

#[test]
fn win_shift_arrows_maximize_vertically_and_preserve_control_variants() {
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, false, false, true)),
        Some(ShortcutAction::MaximizeActiveWindowVertically)
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, false, false, true)),
        Some(ShortcutAction::RestoreActiveWindowVerticalGeometry)
    );
    assert_eq!(
        resolve(keysyms::KEY_Up, modifiers(true, true, false, true)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_Down, modifiers(true, true, false, true)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_Left, modifiers(true, true, false, true)),
        Some(ShortcutAction::MoveActiveWindowToPreviousWorkspace)
    );
    assert_eq!(
        resolve(keysyms::KEY_Right, modifiers(true, true, false, true)),
        Some(ShortcutAction::MoveActiveWindowToNextWorkspace)
    );
}

#[test]
fn win_r_opens_the_shell_owned_run_dialog_without_consuming_modified_variants() {
    assert_eq!(
        resolve(keysyms::KEY_r, modifiers(true, false, false, false)),
        Some(ShortcutAction::OpenRunDialog)
    );
    assert_eq!(
        resolve(keysyms::KEY_r, modifiers(false, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_r, modifiers(true, true, false, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_r, modifiers(true, false, true, false)),
        None
    );
    assert_eq!(
        resolve(keysyms::KEY_r, modifiers(true, false, false, true)),
        None
    );
}
