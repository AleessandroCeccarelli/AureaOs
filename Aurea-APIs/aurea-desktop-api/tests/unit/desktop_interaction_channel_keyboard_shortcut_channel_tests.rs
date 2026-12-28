// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-desktop-api
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::input::keyboard::{
    KeyboardShortcutBinding, KeyboardShortcutId, KeyboardShortcutModifiers,
};

#[test]
fn shell_and_compositor_share_one_live_shortcut_registry() {
    let (sender, receiver) = desktop_interaction_channel();
    let shell = receiver.keyboard_shortcut_settings_controller();
    let compositor = sender.keyboard_shortcut_settings_controller();
    let id = KeyboardShortcutId::new("windows.quick-settings").unwrap();

    shell
        .set_binding(
            &id,
            KeyboardShortcutBinding::new(
                0x71,
                KeyboardShortcutModifiers {
                    super_key: true,
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();

    assert_eq!(
        compositor
            .snapshot()
            .shortcuts
            .iter()
            .find(|shortcut| shortcut.id == id)
            .and_then(|shortcut| shortcut.current_binding)
            .map(|binding| binding.keysym),
        Some(0x71),
    );
}
