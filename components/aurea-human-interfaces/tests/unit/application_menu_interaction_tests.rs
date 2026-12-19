// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCommand, MenuContext};
use aurea_human_interfaces::{
    ApplicationMenuBarState, ApplicationMenuKey, ApplicationMenuPresentation, localization::Locale,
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

    assert_eq!(
        state.handle_key(ApplicationMenuKey::ArrowDown, &menus),
        None
    );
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
    assert_eq!(
        state.handle_key(ApplicationMenuKey::ArrowRight, &menus),
        None
    );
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
    assert!(!state.focus_item(3, &menus));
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
    use aurea_human_interfaces::{
        ApplicationDropdownLayout, ApplicationDropdownLayoutConfig, MenuMetrics, Point,
    };

    let model = ApplicationMenuBar::standard(MenuContext {
        can_new: true,
        can_open_document: true,
        ..MenuContext::default()
    });
    let presentation: Vec<_> = model
        .menus()
        .iter()
        .map(|menu| ApplicationMenuPresentation::new(menu, Locale::Italian))
        .collect();
    let file = presentation
        .iter()
        .find(|menu| menu.category.category == MenuCategory::File)
        .unwrap();
    let widths = vec![48; file.groups.iter().map(|group| group.items.len()).sum()];
    let dropdown = ApplicationDropdownLayout::new(
        file,
        ApplicationDropdownLayoutConfig {
            origin: Point::new(20, 60),
            width: 360,
            metrics: MenuMetrics::default(),
            measured_label_widths: &widths,
            shortcut_column_width: Some(64),
            group_gap: 8,
        },
    )
    .expect("File dropdown");

    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &presentation));
    let new_row = dropdown
        .rows
        .iter()
        .find(|row| row.item.command == MenuCommand::New)
        .unwrap();
    let point = Point::new(
        new_row.layout.row.origin.x + 8,
        new_row.layout.row.origin.y + 8,
    );
    assert_eq!(
        state.press_dropdown(point, &dropdown, &presentation),
        Some(MenuCommand::New)
    );
    assert!(!state.is_open());
}

#[test]
fn outside_pointer_press_dismisses_dropdown_but_inside_press_does_not() {
    use aurea_human_interfaces::{ApplicationMenuBarLayout, ApplicationMenuBarMetrics, Point};

    let menus = menus();
    let bar = ApplicationMenuBarLayout::new(
        aurea_human_interfaces::Rect::new(0, 0, 800, 48),
        ApplicationMenuBarMetrics::default(),
        &[24, 58, 72, 20, 54, 32],
    )
    .expect("menu bar");

    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &menus));
    assert!(!state.press_outside(Point::new(20, 20), &bar, None));
    assert!(state.press_outside(Point::new(700, 500), &bar, None));
    assert!(!state.is_open());
}

#[test]
fn closed_menu_bar_moves_top_level_focus_and_opens_focused_category() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert_eq!(state.focused_menu(), None);
    assert_eq!(
        state.handle_key(ApplicationMenuKey::ArrowRight, &menus),
        None
    );
    assert_eq!(state.focused_menu(), Some(0));
    assert!(!state.is_open());

    assert_eq!(state.handle_key(ApplicationMenuKey::Enter, &menus), None);
    assert!(state.is_open());
    assert_eq!(state.active_menu(), Some(0));
    assert_eq!(state.focused_menu(), Some(0));
    assert_eq!(state.focused_item(), Some(0));
}

#[test]
fn escape_closes_dropdown_but_preserves_category_focus_until_second_escape() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(state.open(2, &menus));
    assert_eq!(state.handle_key(ApplicationMenuKey::Escape, &menus), None);
    assert!(!state.is_open());
    assert_eq!(state.focused_menu(), Some(2));

    assert_eq!(state.handle_key(ApplicationMenuKey::Escape, &menus), None);
    assert_eq!(state.focused_menu(), None);
}

#[test]
fn arrow_up_opens_focused_category_at_last_enabled_command() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert_eq!(
        state.handle_key(ApplicationMenuKey::ArrowRight, &menus),
        None
    );
    assert_eq!(state.handle_key(ApplicationMenuKey::ArrowUp, &menus), None);
    assert_eq!(state.active_menu(), Some(0));
    let last_enabled = menus[0]
        .groups
        .iter()
        .flat_map(|group| group.items.iter())
        .enumerate()
        .filter_map(|(index, item)| item.enabled.then_some(index))
        .last();
    assert_eq!(state.focused_item(), last_enabled);
}

#[test]
fn blur_clears_dropdown_and_top_level_focus() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();

    assert!(state.open(0, &menus));
    state.blur();
    assert!(!state.is_open());
    assert_eq!(state.focused_menu(), None);
    assert_eq!(state.focused_item(), None);
}

#[test]
fn category_visual_state_distinguishes_hover_focus_pressed_and_expanded() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(1, &menus));

    let visual = state.category_visual_state(1, &menus, Some(2), Some(1));
    assert!(visual.enabled);
    assert!(!visual.hovered);
    assert!(visual.focused);
    assert!(visual.pressed);
    assert!(visual.expanded);
    assert!(visual.shows_emphasis());

    let hovered = state.category_visual_state(0, &menus, Some(0), None);
    assert!(hovered.enabled);
    assert!(hovered.hovered);
    assert!(!hovered.expanded);
    assert!(hovered.shows_emphasis());
}

#[test]
fn dropdown_row_visual_state_combines_enabled_hover_focus_press_and_checked() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &menus));

    let row = state.item_visual_state(0, 0, &menus, Some((0, 0)), Some((0, 0)), true);
    assert!(row.enabled);
    assert!(row.hovered);
    assert!(row.focused);
    assert!(row.pressed);
    assert!(row.checked);
    assert!(row.shows_emphasis());

    let disabled = state.item_visual_state(0, 3, &menus, Some((0, 3)), Some((0, 3)), true);
    assert!(!disabled.enabled);
    assert!(!disabled.hovered);
    assert!(!disabled.focused);
    assert!(!disabled.pressed);
    assert!(!disabled.checked);
    assert!(!disabled.shows_emphasis());
}

#[test]
fn row_focus_is_not_leaked_to_an_inactive_dropdown() {
    let menus = menus();
    let mut state = ApplicationMenuBarState::default();
    assert!(state.open(0, &menus));

    let inactive = state.item_visual_state(1, 0, &menus, None, None, false);
    assert!(!inactive.focused);
}
