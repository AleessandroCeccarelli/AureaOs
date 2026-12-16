// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::menus::{ApplicationMenuBar, MenuContext, MenuCommand};
use aurea_human_interfaces::{
    ApplicationMenuBarState, ApplicationMenuKey, ApplicationMenuPresentation,
    localization::Locale,
};

fn menus() -> Vec<ApplicationMenuPresentation> {
    let model = ApplicationMenuBar::standard(MenuContext {
        can_new: true,
        can_open_document: true,
        can_save: true,
        can_undo: true,
        can_redo: true,
        ..MenuContext::default()
    });
    model
        .menus()
        .iter()
        .map(|menu| ApplicationMenuPresentation::new(menu, Locale::Italian))
        .collect()
}

#[test]
fn keyboard_navigation_skips_disabled_items_and_activates_semantic_command() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(state.open(0, &menus));
    assert_eq!(state.active_menu(), Some(0));
    assert_eq!(state.focused_item(), Some(0));

    assert_eq!(state.handle_key(ApplicationMenuKey::ArrowDown, &menus), None);
    assert_eq!(state.focused_item(), Some(1));

    assert_eq!(
        state.handle_key(ApplicationMenuKey::Enter, &menus),
        Some(MenuCommand::Open)
    );
    assert!(!state.is_open());
}

#[test]
fn horizontal_navigation_switches_top_level_menu_and_escape_closes() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(state.open(0, &menus));
    assert_eq!(state.handle_key(ApplicationMenuKey::ArrowRight, &menus), None);
    assert_eq!(state.active_menu(), Some(1));
    assert_eq!(state.focused_item(), Some(0));

    assert_eq!(state.handle_key(ApplicationMenuKey::Escape, &menus), None);
    assert!(!state.is_open());
    assert_eq!(state.focused_item(), None);
}

#[test]
fn disabled_item_cannot_receive_pointer_focus_or_activation() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(state.open(0, &menus));
    assert!(!state.focus_item(2, &menus));
    assert_eq!(state.activate_focused(&menus), Some(MenuCommand::New));
}
