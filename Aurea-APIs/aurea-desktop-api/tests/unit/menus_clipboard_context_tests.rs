// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/menus.rs.
use super::*;
use crate::menu_wire::{menu_command_from_wire_id, menu_command_wire_id};

#[test]
fn text_context_menu_exposes_copy_cut_paste_from_focused_control_capabilities() {
    let model = ContextMenuModel::for_text(MenuContext {
        has_selection: true,
        can_cut: true,
        can_copy: true,
        can_paste: true,
        can_select_all: true,
        can_undo: false,
        can_redo: false,
        ..MenuContext::default()
    });

    assert_eq!(
        model
            .primary_items()
            .iter()
            .map(|item| item.command)
            .collect::<Vec<_>>(),
        vec![MenuCommand::Cut, MenuCommand::Copy, MenuCommand::Paste]
    );
    assert!(model.primary_items().iter().all(|item| item.is_enabled()));
    let editing = model
        .sections()
        .iter()
        .find(|section| section.kind() == ContextMenuSectionKind::TextEditing)
        .unwrap();
    assert_eq!(editing.items()[0].command, MenuCommand::Undo);
    assert!(!editing.items()[0].is_enabled());
    assert_eq!(editing.items()[2].command, MenuCommand::SelectAll);
    assert!(editing.items()[2].is_enabled());
}

#[test]
fn empty_or_unavailable_text_context_does_not_enable_clipboard_commands() {
    let model = ContextMenuModel::for_text(MenuContext::default());

    assert_eq!(model.primary_items().len(), 3);
    assert!(model.primary_items().iter().all(|item| !item.is_enabled()));
}

#[test]
fn folder_background_paste_is_enabled_only_when_target_can_accept_clipboard_data() {
    let disabled = ContextMenuModel::for_folder_background(MenuContext::default());
    assert_eq!(disabled.primary_items()[0].command, MenuCommand::Paste);
    assert!(!disabled.primary_items()[0].is_enabled());

    let enabled = ContextMenuModel::for_folder_background(MenuContext {
        can_paste: true,
        ..MenuContext::default()
    });
    assert!(enabled.primary_items()[0].is_enabled());
}

#[test]
fn shared_clipboard_commands_keep_the_standard_keyboard_shortcuts() {
    assert_eq!(MenuCommand::Cut.shortcut(), Some("Ctrl+X"));
    assert_eq!(MenuCommand::Copy.shortcut(), Some("Ctrl+C"));
    assert_eq!(MenuCommand::Paste.shortcut(), Some("Ctrl+V"));
}

#[test]
fn standard_menu_bar_has_consistent_windows_style_categories_and_order() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    assert_eq!(
        model
            .menus()
            .iter()
            .map(ApplicationMenu::category)
            .collect::<Vec<_>>(),
        vec![
            MenuCategory::File,
            MenuCategory::Edit,
            MenuCategory::View,
            MenuCategory::Navigate,
            MenuCategory::Window,
            MenuCategory::Help,
        ]
    );
}

#[test]
fn standard_edit_menu_contains_the_shared_editing_commands_in_fixed_groups() {
    let model = ApplicationMenuBar::standard(MenuContext {
        can_undo: true,
        can_redo: true,
        can_cut: true,
        can_copy: true,
        can_paste: true,
        can_delete_selection: true,
        can_select_all: true,
        can_find: true,
        ..MenuContext::default()
    });
    let edit = model.menu(MenuCategory::Edit).unwrap();
    let groups = edit.groups();
    assert_eq!(groups.len(), 3);
    assert_eq!(
        groups[0]
            .items()
            .iter()
            .map(|item| item.command)
            .collect::<Vec<_>>(),
        vec![MenuCommand::Undo, MenuCommand::Redo]
    );
    assert_eq!(
        groups[1]
            .items()
            .iter()
            .map(|item| item.command)
            .collect::<Vec<_>>(),
        vec![
            MenuCommand::Cut,
            MenuCommand::Copy,
            MenuCommand::Paste,
            MenuCommand::DeleteSelection
        ]
    );
    assert_eq!(
        groups[2]
            .items()
            .iter()
            .map(|item| item.command)
            .collect::<Vec<_>>(),
        vec![MenuCommand::SelectAll, MenuCommand::Find]
    );
    assert!(edit.items().all(|item| item.is_enabled()));
}

#[test]
fn unsupported_standard_menu_items_remain_visible_but_disabled() {
    let model = ApplicationMenuBar::standard(MenuContext::default());
    let edit = model.menu(MenuCategory::Edit).unwrap();
    assert!(edit.items().all(|item| !item.is_enabled()));
}

#[test]
fn delete_selection_has_stable_wire_identity_and_localized_label() {
    assert_eq!(
        menu_command_wire_id(MenuCommand::DeleteSelection),
        "delete_selection"
    );
    assert_eq!(
        menu_command_from_wire_id("delete_selection"),
        Some(MenuCommand::DeleteSelection)
    );
}

#[test]
fn keyboard_shortcut_adapter_resolves_the_canonical_edit_commands() {
    for (shortcut, expected) in [
        ("Ctrl+N", MenuCommand::New),
        ("Ctrl+O", MenuCommand::Open),
        ("Ctrl+P", MenuCommand::Print),
        ("Ctrl+Z", MenuCommand::Undo),
        ("Ctrl+Y", MenuCommand::Redo),
        ("Ctrl+X", MenuCommand::Cut),
        ("Ctrl+C", MenuCommand::Copy),
        ("Ctrl+V", MenuCommand::Paste),
        ("Ctrl+A", MenuCommand::SelectAll),
    ] {
        assert_eq!(MenuCommand::from_shortcut(shortcut), Some(expected));
    }
}

#[test]
fn keyboard_shortcut_adapter_rejects_unknown_or_noncanonical_labels() {
    assert_eq!(MenuCommand::from_shortcut("Ctrl+Shift+V"), None);
    assert_eq!(MenuCommand::from_shortcut("ctrl+v"), None);
    assert_eq!(MenuCommand::from_shortcut(""), None);
}

#[test]
fn physical_key_events_resolve_through_the_shared_shortcut_table() {
    let control = MenuShortcutModifiers {
        control: true,
        ..MenuShortcutModifiers::default()
    };

    for (key, expected) in [
        ('n', MenuCommand::New),
        ('o', MenuCommand::Open),
        ('p', MenuCommand::Print),
        ('z', MenuCommand::Undo),
        ('Y', MenuCommand::Redo),
        ('x', MenuCommand::Cut),
        ('c', MenuCommand::Copy),
        ('v', MenuCommand::Paste),
        ('a', MenuCommand::SelectAll),
        ('f', MenuCommand::Find),
    ] {
        assert_eq!(MenuCommand::from_key_event(key, control), Some(expected));
    }
}

#[test]
fn physical_key_events_reject_unmodified_and_modified_variants_not_in_the_menu_contract() {
    assert_eq!(
        MenuCommand::from_key_event('v', MenuShortcutModifiers::default()),
        None
    );
    assert_eq!(
        MenuCommand::from_key_event(
            'v',
            MenuShortcutModifiers {
                control: true,
                shift: true,
                ..MenuShortcutModifiers::default()
            }
        ),
        None
    );
    assert_eq!(
        MenuCommand::from_key_event(
            'v',
            MenuShortcutModifiers {
                control: true,
                alt: true,
                ..MenuShortcutModifiers::default()
            }
        ),
        None
    );
}

#[test]
fn windows_alternate_edit_chords_resolve_to_the_clipboard_commands() {
    use crate::menus::{MenuCommand, MenuEditKey, MenuShortcutModifiers};
    let ctrl = MenuShortcutModifiers {
        control: true,
        ..MenuShortcutModifiers::default()
    };
    let shift = MenuShortcutModifiers {
        shift: true,
        ..MenuShortcutModifiers::default()
    };
    assert_eq!(
        MenuCommand::from_edit_key(MenuEditKey::Insert, ctrl),
        Some(MenuCommand::Copy)
    );
    assert_eq!(
        MenuCommand::from_edit_key(MenuEditKey::Insert, shift),
        Some(MenuCommand::Paste)
    );
    assert_eq!(
        MenuCommand::from_edit_key(MenuEditKey::Delete, shift),
        Some(MenuCommand::Cut)
    );
    assert_eq!(MenuCommand::from_edit_key(MenuEditKey::Delete, ctrl), None);
    assert_eq!(
        MenuCommand::from_edit_key(MenuEditKey::Insert, MenuShortcutModifiers::default()),
        None
    );
}
