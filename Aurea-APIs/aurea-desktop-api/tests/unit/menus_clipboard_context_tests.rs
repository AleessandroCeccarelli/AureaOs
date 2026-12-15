// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/menus.rs.
use super::*;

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
