// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use aurea_desktop_api::clipboard::{
    ApplicationClipboard, ClipboardContentClassification, ClipboardError,
    ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType,
    ClipboardOffer, ClipboardOfferId, ClipboardReadStream, ClipboardWriteOffer,
    ClipboardWriteSource,
};
use aurea_human_interfaces::controls::text::{TextBuffer, TextClipboardActions, TextClipboardError};

#[derive(Default)]
struct ClipboardState {
    published: Vec<ClipboardContentClassification>,
    next_error: Option<ClipboardError>,
}

#[derive(Default)]
struct TestClipboard {
    state: Mutex<ClipboardState>,
}

impl TestClipboard {
    fn classifications(&self) -> Vec<ClipboardContentClassification> {
        self.state.lock().unwrap().published.clone()
    }

    fn fail_next_write(&self, error: ClipboardError) {
        self.state.lock().unwrap().next_error = Some(error);
    }
}

impl ApplicationClipboard for TestClipboard {
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        _source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let mut state = self.state.lock().unwrap();
        if let Some(error) = state.next_error.take() {
            return Err(error);
        }
        state.published.push(offer.classification());
        Ok(ClipboardOfferId::from_provider(1))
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

fn selected_buffer() -> TextBuffer {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(6);
    buffer.end_selection();
    buffer
}

#[test]
fn copy_publishes_selected_text_as_sensitive_and_preserves_selection() {
    let clipboard = Arc::new(TestClipboard::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let buffer = selected_buffer();

    assert_eq!(actions.copy(&buffer), Ok(true));
    assert_eq!(buffer.selected_text(), Some("AureaO"));
    assert_eq!(
        clipboard.classifications(),
        vec![ClipboardContentClassification::Sensitive]
    );
}

#[test]
fn copy_without_selection_does_not_publish_an_offer() {
    let clipboard = Arc::new(TestClipboard::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let buffer = TextBuffer::with_text("AureaOS");

    assert_eq!(actions.copy(&buffer), Ok(false));
    assert!(clipboard.classifications().is_empty());
}

#[test]
fn cut_removes_only_the_selection_after_successful_publication() {
    let clipboard = Arc::new(TestClipboard::default());
    let actions = TextClipboardActions::new(clipboard.clone());
    let mut buffer = selected_buffer();

    assert_eq!(actions.cut(&mut buffer), Ok(true));
    assert_eq!(buffer.text(), "S");
    assert_eq!(
        clipboard.classifications(),
        vec![ClipboardContentClassification::Sensitive]
    );
}

#[test]
fn cut_preserves_text_when_clipboard_publication_fails() {
    let clipboard = Arc::new(TestClipboard::default());
    clipboard.fail_next_write(ClipboardError::PermissionDenied);
    let actions = TextClipboardActions::new(clipboard.clone());
    let mut buffer = selected_buffer();

    assert_eq!(
        actions.cut(&mut buffer),
        Err(TextClipboardError::Clipboard(ClipboardError::PermissionDenied))
    );
    assert_eq!(buffer.text(), "AureaOS");
    assert_eq!(buffer.selected_text(), Some("AureaO"));
    assert!(clipboard.classifications().is_empty());
}
