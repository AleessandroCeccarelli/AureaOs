// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex, atomic::AtomicBool, mpsc};

use aurea_human_interfaces::controls::text::{
    TextBuffer, TextClipboardActions, TextClipboardBackend, TextClipboardError,
};

#[derive(Default)]
struct TestState {
    writes: Vec<String>,
    fail_next_write: bool,
}

#[derive(Default)]
struct TestWaylandAdapter {
    state: Mutex<TestState>,
}

impl TestWaylandAdapter {
    fn writes(&self) -> Vec<String> {
        self.state.lock().unwrap().writes.clone()
    }

    fn fail_next_write(&self) {
        self.state.lock().unwrap().fail_next_write = true;
    }
}

impl TextClipboardBackend for TestWaylandAdapter {
    fn has_text(&self) -> bool {
        false
    }

    fn write_text(&self, text: &str) -> Result<(), TextClipboardError> {
        let mut state = self.state.lock().unwrap();
        if state.fail_next_write {
            state.fail_next_write = false;
            return Err(TextClipboardError::Unavailable);
        }
        state.writes.push(text.to_owned());
        Ok(())
    }

    fn request_text_paste(
        &self,
        _cancellation: Arc<AtomicBool>,
    ) -> Result<mpsc::Receiver<Result<String, TextClipboardError>>, TextClipboardError> {
        Err(TextClipboardError::Unavailable)
    }
}

fn selected_buffer() -> TextBuffer {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(6);
    buffer.end_selection();
    buffer
}

#[test]
fn copy_publishes_selected_text_and_preserves_selection() {
    let clipboard = Arc::new(TestWaylandAdapter::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let buffer = selected_buffer();

    assert_eq!(actions.copy(&buffer), Ok(true));
    assert_eq!(buffer.selected_text(), Some("AureaO"));
    assert_eq!(clipboard.writes(), vec!["AureaO"]);
}

#[test]
fn copy_without_selection_does_not_publish_an_offer() {
    let clipboard = Arc::new(TestWaylandAdapter::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let buffer = TextBuffer::with_text("AureaOS");

    assert_eq!(actions.copy(&buffer), Ok(false));
    assert!(clipboard.writes().is_empty());
}

#[test]
fn cut_removes_only_the_selection_after_successful_publication() {
    let clipboard = Arc::new(TestWaylandAdapter::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let mut buffer = selected_buffer();

    assert_eq!(actions.cut(&mut buffer), Ok(true));
    assert_eq!(buffer.text(), "S");
    assert_eq!(clipboard.writes(), vec!["AureaO"]);
}

#[test]
fn cut_preserves_text_when_wayland_publication_fails() {
    let clipboard = Arc::new(TestWaylandAdapter::default());
    clipboard.fail_next_write();
    let actions = TextClipboardActions::new(clipboard.clone());
    let mut buffer = selected_buffer();

    assert_eq!(actions.cut(&mut buffer), Err(TextClipboardError::Unavailable));
    assert_eq!(buffer.text(), "AureaOS");
    assert_eq!(buffer.selected_text(), Some("AureaO"));
    assert!(clipboard.writes().is_empty());
}
