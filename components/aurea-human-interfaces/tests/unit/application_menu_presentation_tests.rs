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

#[test]
fn shortcut_column_uses_the_shared_row_layout_and_rejects_missing_width() {
    use aurea_human_interfaces::{MenuMetrics, Rect};

    let model = ApplicationMenuBar::standard(MenuContext::default());
    let edit = model.menu(MenuCategory::Edit).expect("standard Edit menu");
    let presentation = ApplicationMenuPresentation::new(edit, Locale::Italian);
    let undo = presentation.groups[0]
        .items
        .iter()
        .find(|item| item.command == MenuCommand::Undo)
        .copied()
        .expect("Undo row");

    let layout = undo
        .layout(Rect::new(0, 0, 360, 36), MenuMetrics::default(), 72, Some(56))
        .expect("shortcut row layout");
    assert!(layout.shortcut.is_some());
    assert!(undo
        .layout(Rect::new(0, 0, 360, 36), MenuMetrics::default(), 72, None)
        .is_none());

    let delete = presentation.groups[1]
        .items
        .iter()
        .find(|item| item.command == MenuCommand::DeleteSelection)
        .copied()
        .expect("Delete row");
    assert!(delete
        .layout(Rect::new(0, 0, 360, 36), MenuMetrics::default(), 72, Some(56))
        .is_none());
}
