// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex, atomic::AtomicBool, mpsc};

use aurea_desktop_api::menus::MenuCommand;
use aurea_human_interfaces::controls::text::{
    TextClipboardBackend, TextClipboardError, TextEditor, TextEditorCommandResult,
    TextPastePollResult,
};

#[derive(Default)]
struct TestWaylandAdapter {
    publish: Mutex<Option<mpsc::Sender<Result<(), TextClipboardError>>>>,
}

impl TextClipboardBackend for TestWaylandAdapter {
    fn has_text(&self) -> bool {
        false
    }

    fn request_text_publish(
        &self,
        _text: String,
        _cancellation: Arc<AtomicBool>,
    ) -> Result<mpsc::Receiver<Result<(), TextClipboardError>>, TextClipboardError> {
        let (sender, receiver) = mpsc::channel();
        *self.publish.lock().unwrap() = Some(sender);
        Ok(receiver)
    }

    fn request_text_paste(
        &self,
        _cancellation: Arc<AtomicBool>,
    ) -> Result<mpsc::Receiver<Result<String, TextClipboardError>>, TextClipboardError> {
        Err(TextClipboardError::Unavailable)
    }
}

fn selected_editor(adapter: &Arc<TestWaylandAdapter>) -> TextEditor {
    let mut editor = TextEditor::with_text("AureaOS", adapter.clone());
    editor.buffer_mut().begin_selection(0);
    editor.buffer_mut().update_selection(6);
    editor.buffer_mut().end_selection();
    editor
}

#[test]
fn cut_waits_for_positive_wayland_publication_acknowledgement() {
    let adapter = Arc::new(TestWaylandAdapter::default());
    let mut editor = selected_editor(&adapter);
    let mut pending = match editor.execute_async(MenuCommand::Cut).unwrap() {
        TextEditorCommandResult::PendingPublish(pending) => pending,
        _ => panic!("Cut must be asynchronous"),
    };

    assert_eq!(editor.buffer().text(), "AureaOS");
    adapter
        .publish
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .send(Ok(()))
        .unwrap();
    assert_eq!(
        editor.poll_publish(&mut pending),
        Ok(TextPastePollResult::Applied)
    );
    assert_eq!(editor.buffer().text(), "S");
}

#[test]
fn failed_wayland_publication_preserves_cut_selection_and_text() {
    let adapter = Arc::new(TestWaylandAdapter::default());
    let mut editor = selected_editor(&adapter);
    let mut pending = match editor.execute_async(MenuCommand::Cut).unwrap() {
        TextEditorCommandResult::PendingPublish(pending) => pending,
        _ => panic!("Cut must be asynchronous"),
    };

    adapter
        .publish
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .send(Err(TextClipboardError::TransferFailed))
        .unwrap();
    assert_eq!(
        editor.poll_publish(&mut pending),
        Err(TextClipboardError::TransferFailed)
    );
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.buffer().selected_text(), Some("AureaO"));
}

#[test]
fn stale_editor_state_never_applies_a_late_cut() {
    let adapter = Arc::new(TestWaylandAdapter::default());
    let mut editor = selected_editor(&adapter);
    let mut pending = match editor.execute_async(MenuCommand::Cut).unwrap() {
        TextEditorCommandResult::PendingPublish(pending) => pending,
        _ => panic!("Cut must be asynchronous"),
    };

    editor.set_text("Nuovo testo");
    adapter
        .publish
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .send(Ok(()))
        .unwrap();
    assert_eq!(
        editor.poll_publish(&mut pending),
        Ok(TextPastePollResult::StaleTarget)
    );
    assert_eq!(editor.buffer().text(), "Nuovo testo");
}

#[test]
fn copy_does_not_mutate_buffer_after_publication() {
    let adapter = Arc::new(TestWaylandAdapter::default());
    let mut editor = selected_editor(&adapter);
    let mut pending = match editor.execute_async(MenuCommand::Copy).unwrap() {
        TextEditorCommandResult::PendingPublish(pending) => pending,
        _ => panic!("Copy must be asynchronous"),
    };

    adapter
        .publish
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .send(Ok(()))
        .unwrap();
    assert_eq!(
        editor.poll_publish(&mut pending),
        Ok(TextPastePollResult::Applied)
    );
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.buffer().selected_text(), Some("AureaO"));
}

#[test]
fn focus_loss_cancels_pending_cut_before_late_acknowledgement() {
    let adapter = Arc::new(TestWaylandAdapter::default());
    let mut editor = selected_editor(&adapter);
    let mut pending = match editor.execute_async(MenuCommand::Cut).unwrap() {
        TextEditorCommandResult::PendingPublish(pending) => pending,
        _ => panic!("Cut must be asynchronous"),
    };

    editor.on_focus_lost();
    adapter
        .publish
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .send(Ok(()))
        .unwrap();
    assert_eq!(
        editor.poll_publish(&mut pending),
        Ok(TextPastePollResult::StaleTarget)
    );
    assert_eq!(editor.buffer().text(), "AureaOS");
    assert_eq!(editor.buffer().selected_text(), Some("AureaO"));
}
