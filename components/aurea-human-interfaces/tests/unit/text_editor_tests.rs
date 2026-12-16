// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use crate::controls::text::{TextClipboardCommandResult, TextEditor};
use aurea_desktop_api::clipboard::{
    ApplicationClipboard, ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId,
    ClipboardHistoryQuery, ClipboardMimeType, ClipboardOffer, ClipboardOfferId,
    ClipboardReadStream, ClipboardWriteOffer,
};
use aurea_desktop_api::menus::{MenuCommand, MenuShortcutModifiers};

struct UnavailableClipboard;

impl ApplicationClipboard for UnavailableClipboard {
    fn write(
        &self,
        _offer: ClipboardWriteOffer,
        _source: Arc<dyn aurea_desktop_api::clipboard::ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    fn current(&self) -> Result<Option<ClipboardOffer>, ClipboardError> {
        Ok(None)
    }

    fn read_current(
        &self,
        _mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    fn history(
        &self,
        _query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        Ok(Vec::new())
    }

    fn read_history(
        &self,
        _entry: ClipboardHistoryEntryId,
        _mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    fn clear_history(&self) -> Result<(), ClipboardError> {
        Ok(())
    }
}

fn editor(text: &str) -> TextEditor {
    TextEditor::with_text(text, Arc::new(UnavailableClipboard))
}

#[test]
fn shared_edit_commands_select_and_delete_the_focused_editor_text() {
    let mut editor = editor("AureaOS");

    assert!(matches!(
        editor.execute(MenuCommand::SelectAll),
        Ok(TextClipboardCommandResult::Applied)
    ));
    assert_eq!(editor.buffer().selected_text(), Some("AureaOS"));

    assert!(matches!(
        editor.execute(MenuCommand::DeleteSelection),
        Ok(TextClipboardCommandResult::Applied)
    ));
    assert_eq!(editor.buffer().text(), "");
}

#[test]
fn copy_without_selection_does_not_contact_clipboard() {
    let editor = editor("AureaOS");
    assert_eq!(editor.copy(), Ok(false));
}

#[test]
fn paste_replaces_the_selection_after_worker_data_is_applied() {
    let mut editor = editor("AureaOS");
    editor.buffer_mut().begin_selection(0);
    editor.buffer_mut().update_selection(6);
    editor.buffer_mut().end_selection();

    editor.apply_paste("Roma");
    assert_eq!(editor.buffer().text(), "RomaS");
}

#[test]
fn unavailable_current_clipboard_is_reported_without_mutating_editor() {
    let editor = editor("AureaOS");
    assert!(matches!(
        editor.request_paste(),
        Err(crate::controls::text::TextClipboardError::Clipboard(
            ClipboardError::ProviderUnavailable
        ))
    ));
    assert_eq!(editor.buffer().text(), "AureaOS");
}

#[test]
fn text_editor_is_created_from_the_shared_application_context() {
    let context = aurea_desktop_api::application::ApplicationContext::new(
        aurea_desktop_api::application::ApplicationServices::new(Some(Arc::new(
            UnavailableClipboard,
        ))),
    );
    let mut editor = TextEditor::from_application(&context)
        .expect("launcher supplied the shared Clipboard capability");

    editor.buffer_mut().insert_text("AureaOS");
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.copy(), Ok(false));
}

#[test]
fn text_editor_is_not_constructed_when_clipboard_capability_is_absent() {
    let context = aurea_desktop_api::application::ApplicationContext::default();
    assert!(TextEditor::from_application(&context).is_none());
}

#[test]
fn failed_clipboard_write_keeps_cut_selection_and_text_unchanged() {
    let mut editor = editor("AureaOS");
    editor.buffer_mut().begin_selection(0);
    editor.buffer_mut().update_selection(5);
    editor.buffer_mut().end_selection();

    assert!(matches!(
        editor.cut(),
        Err(crate::controls::text::TextClipboardError::Clipboard(
            ClipboardError::ProviderUnavailable
        ))
    ));
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.buffer().selected_text(), Some("Aurea"));
}

#[test]
fn keyboard_shortcuts_use_the_same_text_editor_command_dispatcher() {
    let mut editor = editor("AureaOS");

    assert!(matches!(
        editor.execute_shortcut_async("Ctrl+A"),
        Ok(Some(crate::controls::text::TextEditorCommandResult::Immediate(
            TextClipboardCommandResult::Applied
        )))
    ));
    assert_eq!(editor.buffer().selected_text(), Some("AureaOS"));

    assert!(matches!(editor.execute_shortcut_async("Ctrl+Shift+V"), Ok(None)));
    assert_eq!(editor.buffer().selected_text(), Some("AureaOS"));
}


#[test]
fn focused_text_control_routes_physical_ctrl_a_to_select_all() {
    let mut editor = editor("AureaOS");
    let result = editor
        .handle_key_shortcut_async(
            'a',
            MenuShortcutModifiers {
                control: true,
                ..MenuShortcutModifiers::default()
            },
        )
        .expect("shortcut dispatch succeeds");

    assert!(matches!(
        result,
        Some(crate::controls::text::TextEditorCommandResult::Immediate(
            TextClipboardCommandResult::Applied
        ))
    ));
    assert_eq!(editor.buffer().selected_text(), Some("AureaOS"));
}

#[test]
fn focused_text_control_does_not_consume_unmapped_key_events() {
    let mut editor = editor("AureaOS");
    let result = editor
        .handle_key_shortcut_async(
            'v',
            MenuShortcutModifiers {
                control: true,
                shift: true,
                ..MenuShortcutModifiers::default()
            },
        )
        .expect("unmapped event is not an execution error");

    assert!(result.is_none());
    assert_eq!(editor.buffer().text(), "AureaOS");
}
