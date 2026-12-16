// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCategory, MenuContext};
use aurea_human_interfaces::{
    ApplicationDropdownLayout, ApplicationMenuBarLayout, ApplicationMenuBarMetrics,
    ApplicationMenuPresentation, MenuMetrics, Rect, localization::Locale,
};

#[test]
fn menu_bar_layout_preserves_order_and_rejects_horizontal_overflow() {
    let layout = ApplicationMenuBarLayout::new(
        Rect::new(0, 0, 520, 48),
        ApplicationMenuBarMetrics::default(),
        &[24, 58, 72, 20, 54, 32],
    ).expect("menu bar geometry");
    assert_eq!(layout.items.len(), MenuCategory::ORDER.len());
    assert!(layout.items.windows(2).all(|pair| pair[0].origin.x < pair[1].origin.x));
    assert!(ApplicationMenuBarLayout::new(
        Rect::new(0, 0, 100, 48),
        ApplicationMenuBarMetrics::default(),
        &[80, 80],
    ).is_none());
}

#[test]
fn dropdown_reserves_one_shortcut_column_for_rows_without_shortcuts() {
    let model = ApplicationMenuBar::standard(MenuContext {
        can_undo: true,
        can_redo: true,
        can_cut: true,
        can_copy: true,
        can_paste: true,
        can_select_all: true,
        can_find: true,
        ..MenuContext::default()
    });
    let edit = ApplicationMenuPresentation::new(
        model.menu(MenuCategory::Edit).expect("Edit menu"),
        Locale::Italian,
    );
    let widths = vec![72; edit.groups.iter().map(|group| group.items.len()).sum()];
    let layout = ApplicationDropdownLayout::new(
        &edit, 10, 50, 420, MenuMetrics::default(), &widths, Some(64), 8,
    ).expect("dropdown layout");

    assert_eq!(layout.rows.len(), widths.len());
    assert_eq!(layout.separators.len(), 2);
    let undo = layout.rows.iter().find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::Undo).unwrap();
    let delete = layout.rows.iter().find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::DeleteSelection).unwrap();
    assert!(undo.layout.shortcut.is_some());
    assert!(delete.layout.shortcut.is_none());
    assert_eq!(undo.item.shortcut, Some("Ctrl+Z"));
    assert_eq!(undo.item.label, "Annulla");
    assert!(undo.item.enabled);
    assert_eq!(delete.item.command, aurea_desktop_api::menus::MenuCommand::DeleteSelection);
    assert!(!delete.item.enabled);
    assert!(undo.group_index < layout.rows.iter().find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::Copy).unwrap().group_index);
    assert_eq!(undo.layout.label.size.width, delete.layout.label.size.width);
    assert!(layout.rows.windows(2).all(|pair| pair[0].layout.row.origin.y < pair[1].layout.row.origin.y));
}

#[test]
fn dropdown_rejects_incomplete_text_measurements_and_too_narrow_width() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    let file = ApplicationMenuPresentation::new(
        model.menu(MenuCategory::File).expect("File menu"),
        Locale::Italian,
    );
    assert!(ApplicationDropdownLayout::new(
        &file, 0, 0, 300, MenuMetrics::default(), &[40], None, 8,
    ).is_none());
    let count = file.groups.iter().map(|group| group.items.len()).sum();
    assert!(ApplicationDropdownLayout::new(
        &file, 0, 0, 80, MenuMetrics::default(), &vec![60; count], Some(64), 8,
    ).is_none());
}


#[test]
fn dropdown_group_separators_are_inset_from_surface_edges() {
    let model = ApplicationMenuBar::standard(MenuContext {
        can_undo: true,
        can_redo: true,
        can_cut: true,
        can_copy: true,
        can_paste: true,
        can_select_all: true,
        can_find: true,
        ..MenuContext::default()
    });
    let edit = ApplicationMenuPresentation::new(
        model.menu(MenuCategory::Edit).expect("Edit menu"),
        Locale::Italian,
    );
    let widths = vec![48; edit.groups.iter().map(|group| group.items.len()).sum()];
    let metrics = MenuMetrics::default();
    let layout = ApplicationDropdownLayout::new(
        &edit, 20, 40, 400, metrics, &widths, Some(64), 8,
    ).expect("dropdown layout");

    assert_eq!(layout.separators.len(), 2);
    for separator in &layout.separators {
        assert_eq!(separator.origin.x, 20 + metrics.horizontal_padding as i32);
        assert_eq!(separator.size.width, 400 - metrics.horizontal_padding * 2);
        assert_eq!(separator.size.height, 1);
    }
}
