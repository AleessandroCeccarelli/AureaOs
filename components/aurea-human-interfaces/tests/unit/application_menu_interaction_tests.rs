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


#[test]
fn pointer_click_switches_menu_and_hover_switches_only_while_open() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(!state.hover_menu(1, &menus));
    assert!(state.press_menu(0, &menus));
    assert_eq!(state.active_menu(), Some(0));
    assert!(state.hover_menu(1, &menus));
    assert_eq!(state.active_menu(), Some(1));
    assert!(state.press_menu(1, &menus));
    assert!(!state.is_open());
}

#[test]
fn pointer_dropdown_hit_testing_activates_only_enabled_rows() {
    use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCategory, MenuContext};
    use aurea_human_interfaces::{ApplicationDropdownLayout, MenuMetrics, Point};

    let model = ApplicationMenuBar::standard(MenuContext {
        can_new: true,
        can_open_document: true,
        ..MenuContext::default()
    });
    let presentation: Vec<_> = model.menus().iter()
        .map(|menu| ApplicationMenuPresentation::new(menu, Locale::Italian))
        .collect();
    let file = presentation.iter().find(|menu| menu.category.category == MenuCategory::File).unwrap();
    let widths = vec![48; file.groups.iter().map(|group| group.items.len()).sum()];
    let dropdown = ApplicationDropdownLayout::new(
        file, 20, 60, 360, MenuMetrics::default(), &widths, Some(64), 8,
    ).expect("File dropdown");

    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &presentation));
    let new_row = dropdown.rows.iter().find(|row| row.command == MenuCommand::New).unwrap();
    let point = Point::new(new_row.layout.row.origin.x + 8, new_row.layout.row.origin.y + 8);
    assert_eq!(state.press_dropdown(point, &dropdown, &presentation), Some(MenuCommand::New));
    assert!(!state.is_open());
}

#[test]
fn outside_pointer_press_dismisses_dropdown_but_inside_press_does_not() {
    use aurea_human_interfaces::{
        ApplicationMenuBarLayout, ApplicationMenuBarMetrics, Point,
    };

    let menus = menus();
    let bar = ApplicationMenuBarLayout::new(
        aurea_human_interfaces::Rect::new(0, 0, 800, 48),
        ApplicationMenuBarMetrics::default(),
        &[24, 58, 72, 20, 54, 32],
    ).expect("menu bar");

    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &menus));
    assert!(!state.press_outside(Point::new(20, 20), &bar, None));
    assert!(state.press_outside(Point::new(700, 500), &bar, None));
    assert!(!state.is_open());
}
