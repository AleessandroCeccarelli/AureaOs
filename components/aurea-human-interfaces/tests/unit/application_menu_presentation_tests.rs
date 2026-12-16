// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCategory, MenuCommand, MenuContext};
use aurea_human_interfaces::{ApplicationMenuPresentation, localization::Locale};

#[test]
fn application_menu_rows_expose_only_canonical_shortcuts() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    let edit = model.menu(MenuCategory::Edit).expect("standard Edit menu");
    let presentation = ApplicationMenuPresentation::new(edit, Locale::Italian);

    let undo = presentation.groups[0]
        .items
        .iter()
        .find(|item| item.command == MenuCommand::Undo)
        .expect("Undo row");
    assert_eq!(undo.shortcut, Some("Ctrl+Z"));
    assert_eq!(undo.accessible_label(), format!("{} (Ctrl+Z)", undo.label));

    let delete = presentation.groups[1]
        .items
        .iter()
        .find(|item| item.command == MenuCommand::DeleteSelection)
        .expect("Delete row");
    assert_eq!(delete.shortcut, None);
}

#[test]
fn application_menu_shortcut_is_independent_of_command_enabled_state() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    let edit = model.menu(MenuCategory::Edit).expect("standard Edit menu");
    let presentation = ApplicationMenuPresentation::new(edit, Locale::Italian);
    let undo = presentation.groups[0]
        .items
        .iter()
        .find(|item| item.command == MenuCommand::Undo)
        .expect("Undo row");

    assert!(!undo.enabled);
    assert_eq!(undo.shortcut, Some("Ctrl+Z"));
}
