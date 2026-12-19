// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCategory, MenuContext};
use aurea_human_interfaces::{
    ApplicationDropdownLayout, ApplicationDropdownLayoutConfig, ApplicationMenuBarLayout,
    ApplicationMenuBarMetrics, ApplicationMenuPresentation, MenuMetrics, Rect,
    localization::Locale,
};

#[test]
fn menu_bar_layout_preserves_order_and_rejects_horizontal_overflow() {
    let layout = ApplicationMenuBarLayout::new(
        Rect::new(0, 0, 520, 48),
        ApplicationMenuBarMetrics::default(),
        &[24, 58, 72, 20, 54, 32],
    )
    .expect("menu bar geometry");
    assert_eq!(layout.items.len(), MenuCategory::ORDER.len());
    assert!(
        layout
            .items
            .windows(2)
            .all(|pair| pair[0].origin.x < pair[1].origin.x)
    );
    assert!(
        ApplicationMenuBarLayout::new(
            Rect::new(0, 0, 100, 48),
            ApplicationMenuBarMetrics::default(),
            &[80, 80],
        )
        .is_none()
    );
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
        &edit,
        ApplicationDropdownLayoutConfig {
            origin: aurea_human_interfaces::Point::new(10, 50),
            width: 420,
            metrics: MenuMetrics::default(),
            measured_label_widths: &widths,
            shortcut_column_width: Some(64),
            group_gap: 8,
        },
    )
    .expect("dropdown layout");

    assert_eq!(layout.rows.len(), widths.len());
    assert_eq!(layout.separators.len(), 2);
    let undo = layout
        .rows
        .iter()
        .find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::Undo)
        .unwrap();
    let delete = layout
        .rows
        .iter()
        .find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::DeleteSelection)
        .unwrap();
    assert!(undo.layout.shortcut.is_some());
    assert!(delete.layout.shortcut.is_none());
    assert_eq!(undo.item.shortcut, Some("Ctrl+Z"));
    assert_eq!(undo.item.label, "Annulla");
    assert!(undo.item.enabled);
    assert_eq!(
        delete.item.command,
        aurea_desktop_api::menus::MenuCommand::DeleteSelection
    );
    assert!(!delete.item.enabled);
    assert!(
        undo.group_index
            < layout
                .rows
                .iter()
                .find(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::Copy)
                .unwrap()
                .group_index
    );
    assert_eq!(undo.layout.label.size.width, delete.layout.label.size.width);
    assert!(
        layout
            .rows
            .windows(2)
            .all(|pair| pair[0].layout.row.origin.y < pair[1].layout.row.origin.y)
    );
}

#[test]
fn dropdown_rejects_incomplete_text_measurements_and_too_narrow_width() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    let file = ApplicationMenuPresentation::new(
        model.menu(MenuCategory::File).expect("File menu"),
        Locale::Italian,
    );
    assert!(
        ApplicationDropdownLayout::new(
            &file,
            ApplicationDropdownLayoutConfig {
                origin: aurea_human_interfaces::Point::new(0, 0),
                width: 300,
                metrics: MenuMetrics::default(),
                measured_label_widths: &[40],
                shortcut_column_width: None,
                group_gap: 8
            },
        )
        .is_none()
    );
    let count = file.groups.iter().map(|group| group.items.len()).sum();
    assert!(
        ApplicationDropdownLayout::new(
            &file,
            ApplicationDropdownLayoutConfig {
                origin: aurea_human_interfaces::Point::new(0, 0),
                width: 80,
                metrics: MenuMetrics::default(),
                measured_label_widths: &vec![60; count],
                shortcut_column_width: Some(64),
                group_gap: 8
            },
        )
        .is_none()
    );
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
        &edit,
        ApplicationDropdownLayoutConfig {
            origin: aurea_human_interfaces::Point::new(20, 40),
            width: 400,
            metrics,
            measured_label_widths: &widths,
            shortcut_column_width: Some(64),
            group_gap: 8,
        },
    )
    .expect("dropdown layout");

    assert_eq!(layout.separators.len(), 2);
    for separator in &layout.separators {
        assert_eq!(separator.origin.x, 20 + metrics.horizontal_padding as i32);
        assert_eq!(separator.size.width, 400 - metrics.horizontal_padding * 2);
        assert_eq!(separator.size.height, 1);
    }
}

#[test]
fn frame_ready_rows_combine_content_geometry_and_interaction_state() {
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
    let menus = vec![edit.clone()];
    let widths = vec![64; edit.groups.iter().map(|group| group.items.len()).sum()];
    let layout = ApplicationDropdownLayout::new(
        &edit,
        ApplicationDropdownLayoutConfig {
            origin: aurea_human_interfaces::Point::new(0, 40),
            width: 420,
            metrics: MenuMetrics::default(),
            measured_label_widths: &widths,
            shortcut_column_width: Some(64),
            group_gap: 8,
        },
    )
    .expect("dropdown layout");
    let undo_index = layout
        .rows
        .iter()
        .position(|row| row.item.command == aurea_desktop_api::menus::MenuCommand::Undo)
        .expect("Undo row");
    let mut state = aurea_human_interfaces::ApplicationMenuBarState::default();
    assert!(state.open(0, &menus));

    let frame = layout.present_rows(&state, 0, &menus, Some(undo_index), None, &[undo_index]);
    let undo = &frame[undo_index];
    assert_eq!(
        undo.item.command,
        aurea_desktop_api::menus::MenuCommand::Undo
    );
    assert_eq!(undo.item.symbol, layout.rows[undo_index].item.symbol);
    assert_eq!(undo.layout, layout.rows[undo_index].layout);
    assert!(undo.visual_state.enabled);
    assert!(undo.visual_state.hovered);
    assert!(undo.visual_state.focused);
    assert!(undo.visual_state.checked);
    assert!(undo.visual_state.shows_emphasis());

    let disabled_index = layout
        .rows
        .iter()
        .position(|row| !row.item.enabled)
        .expect("disabled command row");
    let disabled = &frame[disabled_index];
    assert!(!disabled.visual_state.enabled);
    assert!(!disabled.visual_state.hovered);
    assert!(!disabled.visual_state.focused);
    assert!(!disabled.visual_state.checked);
}
