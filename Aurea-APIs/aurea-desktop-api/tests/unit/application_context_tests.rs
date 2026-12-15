// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use aurea_desktop_api::{
    application::{ApplicationContext, ApplicationServices},
    clipboard::{
        ApplicationClipboard, ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId,
        ClipboardHistoryQuery, ClipboardMimeType, ClipboardOffer, ClipboardOfferId,
        ClipboardReadStream, ClipboardWriteOffer, ClipboardWriteSource,
    },
};

struct TestClipboard;

impl ApplicationClipboard for TestClipboard {
    fn write(
        &self,
        _offer: ClipboardWriteOffer,
        _source: Arc<dyn ClipboardWriteSource>,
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

#[test]
fn launcher_injected_clipboard_is_available_through_application_context() {
    let clipboard: Arc<dyn ApplicationClipboard> = Arc::new(TestClipboard);
    let context = ApplicationContext::new(ApplicationServices::new(Some(Arc::clone(&clipboard))));

    assert!(context.clipboard().is_some());
    assert!(context.services().clipboard().is_some());
}

#[test]
fn applications_without_clipboard_capability_receive_no_clipboard_handle() {
    let context = ApplicationContext::new(ApplicationServices::default());
    assert!(context.clipboard().is_none());
}

#[test]
fn cloned_application_contexts_share_the_same_clipboard_capability() {
    let clipboard: Arc<dyn ApplicationClipboard> = Arc::new(TestClipboard);
    let context = ApplicationContext::with_clipboard(Arc::clone(&clipboard));
    let clone = context.clone();

    let original_handle = context.clipboard().expect("Clipboard capability");
    let cloned_handle = clone.clipboard().expect("cloned Clipboard capability");

    assert!(Arc::ptr_eq(&original_handle, &cloned_handle));
    assert!(Arc::ptr_eq(&original_handle, &clipboard));
}

#[test]
fn service_builder_keeps_clipboard_optional_without_a_fake_fallback() {
    let services = ApplicationServices::default();
    assert!(services.clipboard().is_none());

    let clipboard: Arc<dyn ApplicationClipboard> = Arc::new(TestClipboard);
    let services = ApplicationServices::with_clipboard(Arc::clone(&clipboard));
    assert!(Arc::ptr_eq(
        &services.clipboard().expect("Clipboard capability"),
        &clipboard
    ));
}
