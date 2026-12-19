// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, atomic::AtomicBool, mpsc};

use crate::controls::text::{
    TextClipboardBackend, TextClipboardCommandResult, TextClipboardError, TextEditor,
};
use aurea_desktop_api::menus::{MenuCommand, MenuShortcutModifiers};

struct UnavailableWaylandAdapter;

impl TextClipboardBackend for UnavailableWaylandAdapter {
    fn has_text(&self) -> bool {
        false
    }

    fn request_text_publish(
        &self,
        _text: String,
        _cancellation: Arc<AtomicBool>,
    ) -> Result<mpsc::Receiver<Result<(), TextClipboardError>>, TextClipboardError> {
        Err(TextClipboardError::Unavailable)
    }

    fn request_text_paste(
        &self,
        _cancellation: Arc<AtomicBool>,
    ) -> Result<mpsc::Receiver<Result<String, TextClipboardError>>, TextClipboardError> {
        Err(TextClipboardError::Unavailable)
    }
}

fn editor(text: &str) -> TextEditor {
    TextEditor::with_text(text, Arc::new(UnavailableWaylandAdapter))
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
fn copy_and_cut_cannot_use_the_synchronous_dispatch_path() {
    let mut editor = editor("AureaOS");
    assert!(matches!(
        editor.execute(MenuCommand::Copy),
        Ok(TextClipboardCommandResult::Unsupported)
    ));
    assert!(matches!(
        editor.execute(MenuCommand::Cut),
        Ok(TextClipboardCommandResult::Unsupported)
    ));
    assert_eq!(editor.buffer().text(), "AureaOS");
}

#[test]
fn paste_replaces_the_selection_after_host_data_is_applied() {
    let mut editor = editor("AureaOS");
    editor.buffer_mut().begin_selection(0);
    editor.buffer_mut().update_selection(6);
    editor.buffer_mut().end_selection();

    editor.apply_paste("Roma");
    assert_eq!(editor.buffer().text(), "RomaS");
}

#[test]
fn unavailable_wayland_adapter_is_reported_without_mutating_editor() {
    let editor = editor("AureaOS");
    assert!(matches!(
        editor.request_paste(Arc::new(AtomicBool::new(false))),
        Err(TextClipboardError::Unavailable)
    ));
    assert_eq!(editor.buffer().text(), "AureaOS");
}

#[test]
fn failed_async_publish_keeps_cut_selection_and_text_unchanged() {
    let mut editor = editor("AureaOS");
    editor.buffer_mut().begin_selection(0);
    editor.buffer_mut().update_selection(5);
    editor.buffer_mut().end_selection();

    assert_eq!(
        editor.request_publish_async(true).err(),
        Some(TextClipboardError::Unavailable)
    );
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.buffer().selected_text(), Some("Aurea"));
}

#[test]
fn keyboard_shortcuts_use_the_same_text_editor_command_dispatcher() {
    let mut editor = editor("AureaOS");

    assert!(matches!(
        editor.execute_shortcut_async("Ctrl+A"),
        Ok(Some(
            crate::controls::text::TextEditorCommandResult::Immediate(
                TextClipboardCommandResult::Applied
            )
        ))
    ));
    assert_eq!(editor.buffer().selected_text(), Some("AureaOS"));

    assert!(matches!(
        editor.execute_shortcut_async("Ctrl+Shift+V"),
        Ok(None)
    ));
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
