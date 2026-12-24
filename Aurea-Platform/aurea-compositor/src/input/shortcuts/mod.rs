// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global desktop shortcut registry and resolution entry point.
//!
//! Application-level shortcuts remain owned by the focused Wayland client.

mod action;
mod workspace;

pub use action::ShortcutAction;
use aurea_desktop_api::input::keyboard::{
    KeyboardShortcutSettingsController, KeyboardShortcutSettingsSnapshot,
};
use smithay::input::keyboard::{Keysym, ModifiersState};

/// Resolves a registered desktop shortcut to its semantic action.
pub fn resolve_shortcut(keysym: Keysym, modifiers: ModifiersState) -> Option<ShortcutAction> {
    workspace::resolve(keysym.raw(), modifiers)
}

/// Resolves a shortcut using the current user-editable AureaOS catalogue.
///
/// Only semantic actions implemented by this compositor are accepted. Unknown
/// catalogue IDs fail closed and remain available to the focused Wayland client.
pub fn resolve_configured_shortcut(
    keysym: Keysym,
    modifiers: ModifiersState,
    settings: &KeyboardShortcutSettingsController,
) -> Option<ShortcutAction> {
    resolve_from_snapshot(keysym.raw(), modifiers, &settings.snapshot()).or_else(|| {
        // These two compositor primitives are not ordinary remappable chords:
        // Super is a modifier/tap gesture, while Escape dismisses owned chrome.
        if modifiers.logo || modifiers.ctrl || modifiers.alt || modifiers.shift {
            return None;
        }
        match keysym.raw() {
            0xff1b => Some(ShortcutAction::DismissPanel),
            0xffeb | 0xffec => Some(ShortcutAction::ToggleLauncher),
            _ => None,
        }
    })
}

fn resolve_from_snapshot(
    keysym: u32,
    modifiers: ModifiersState,
    snapshot: &KeyboardShortcutSettingsSnapshot,
) -> Option<ShortcutAction> {
    let matched = snapshot.shortcuts.iter().find(|shortcut| {
        let Some(binding) = shortcut.current_binding else {
            return false;
        };
        binding.keysym == keysym
            && binding.modifiers.super_key == modifiers.logo
            && binding.modifiers.ctrl == modifiers.ctrl
            && binding.modifiers.alt == modifiers.alt
            && binding.modifiers.shift == modifiers.shift
    })?;

    use ShortcutAction as Action;
    Some(match matched.id.as_str() {
        "windows.task-view" => Action::ShowOverview,
        "windows.snap-layouts" => Action::ShowSnapLayouts,
        "windows.quick-settings" => Action::ToggleQuickSettings,
        "windows.clipboard-history" => Action::ShowClipboardHistory,
        "windows.notifications" => Action::ToggleNotificationCenter,
        "windows.settings" => Action::OpenSystemSettings,
        "windows.accessibility" => Action::OpenAccessibilitySettings,
        "windows.display" => Action::OpenDisplaySettings,
        "windows.sound" => Action::OpenSoundSettings,
        "windows.file-manager" => Action::OpenFides,
        "windows.run" => Action::OpenRunDialog,
        "windows.show-desktop" => Action::ToggleShowDesktop,
        "windows.minimize-all" => Action::MinimizeAllWindows,
        "windows.restore-all" => Action::RestoreMinimizedWindows,
        "windows.minimize-others" => Action::MinimizeOtherWindows,
        "windows.snap-left" => Action::SnapActiveWindowLeft,
        "windows.snap-right" => Action::SnapActiveWindowRight,
        "windows.maximize" => Action::MaximizeActiveWindow,
        "windows.minimize-restore" => Action::MinimizeOrRestoreActiveWindow,
        "windows.move-monitor-left" => Action::MoveActiveWindowToPreviousOutput,
        "windows.move-monitor-right" => Action::MoveActiveWindowToNextOutput,
        "windows.maximize-vertical" => Action::MaximizeActiveWindowVertically,
        "windows.restore-vertical" => Action::RestoreActiveWindowVerticalGeometry,
        "windows.snap-top" => Action::SnapActiveWindowTop,
        "windows.snap-bottom" => Action::SnapActiveWindowBottom,
        "workspaces.create" => Action::CreateWorkspace,
        "workspaces.close" => Action::RemoveWorkspace,
        "workspaces.previous" => Action::PreviousWorkspace,
        "workspaces.next" => Action::NextWorkspace,
        "workspaces.move-window-previous" => Action::MoveActiveWindowToPreviousWorkspace,
        "workspaces.move-window-next" => Action::MoveActiveWindowToNextWorkspace,
        "windows.emoji-picker" => Action::ToggleEmojiPicker,
        _ => return None,
    })
}

#[cfg(test)]
mod configured_tests {
    use super::*;
    use aurea_desktop_api::input::keyboard::{
        KeyboardShortcutId, default_keyboard_shortcut_catalogue,
    };

    #[test]
    fn configured_resolver_uses_the_current_binding_and_semantic_action() {
        let settings = KeyboardShortcutSettingsController::in_memory();
        settings.publish_catalogue(default_keyboard_shortcut_catalogue());
        let action = resolve_from_snapshot(
            0x61,
            ModifiersState {
                logo: true,
                ..ModifiersState::default()
            },
            &settings.snapshot(),
        );
        assert_eq!(action, Some(ShortcutAction::ToggleQuickSettings));
    }

    #[test]
    fn windows_virtual_desktop_shortcuts_resolve_to_lifecycle_actions() {
        let settings = KeyboardShortcutSettingsController::in_memory();
        settings.publish_catalogue(default_keyboard_shortcut_catalogue());
        let snapshot = settings.snapshot();
        assert_eq!(
            resolve_from_snapshot(
                0x64,
                ModifiersState {
                    logo: true,
                    ctrl: true,
                    ..ModifiersState::default()
                },
                &snapshot,
            ),
            Some(ShortcutAction::CreateWorkspace),
        );
        assert_eq!(
            resolve_from_snapshot(
                0xffc1,
                ModifiersState {
                    logo: true,
                    ctrl: true,
                    ..ModifiersState::default()
                },
                &snapshot,
            ),
            Some(ShortcutAction::RemoveWorkspace),
        );
    }

    #[test]
    fn every_published_default_shortcut_resolves_to_a_real_compositor_action() {
        let settings = KeyboardShortcutSettingsController::in_memory();
        settings.publish_catalogue(default_keyboard_shortcut_catalogue());
        let snapshot = settings.snapshot();

        for shortcut in &snapshot.shortcuts {
            let binding = shortcut
                .current_binding
                .expect("default shortcut is enabled");
            let modifiers = ModifiersState {
                logo: binding.modifiers.super_key,
                ctrl: binding.modifiers.ctrl,
                alt: binding.modifiers.alt,
                shift: binding.modifiers.shift,
                ..ModifiersState::default()
            };
            assert!(
                resolve_from_snapshot(binding.keysym, modifiers, &snapshot).is_some(),
                "published shortcut has no compositor action: {}",
                shortcut.id.as_str(),
            );
        }
    }

    #[test]
    fn disabled_shortcuts_are_not_consumed() {
        let settings = KeyboardShortcutSettingsController::in_memory();
        settings.publish_catalogue(default_keyboard_shortcut_catalogue());
        let id = KeyboardShortcutId::new("windows.quick-settings").unwrap();
        settings.disable(&id).unwrap();
        assert_eq!(
            resolve_from_snapshot(
                0x61,
                ModifiersState {
                    logo: true,
                    ..ModifiersState::default()
                },
                &settings.snapshot(),
            ),
            None
        );
    }
}
