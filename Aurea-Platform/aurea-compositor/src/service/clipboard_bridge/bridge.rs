// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The decision for each selection change.

use std::sync::Arc;

use aurea_clipboard::{ClipboardService, history_capture_mime_types};
use aurea_desktop_api::clipboard::{ClipboardMimeType, selection_is_sensitive};

use super::{
    port::{SelectionChange, SelectionPort},
    stream_source::SelectionStreamSource,
};

/// What became of one selection change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionOutcome {
    /// There was no change.
    Nothing,
    /// The selection was cleared.
    Cleared,
    /// No Clipboard service is attached, or history keeps nothing: the owner
    /// was not asked for its data.
    NotRecorded,
    /// The selection is marked sensitive: the owner was not asked for its data.
    Sensitive,
    /// None of the offered types is one history retains, or the owner would
    /// not hand any of them over.
    NothingToRead,
    /// The data was handed to the history worker.
    Queued,
}

/// Hands each new selection to the Clipboard service's history.
#[derive(Default)]
pub struct ClipboardBridge {
    service: Option<Arc<ClipboardService>>,
}

impl ClipboardBridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Connects the Clipboard service whose history records the copies.
    pub fn attach_service(&mut self, service: Arc<ClipboardService>) {
        self.service = Some(service);
    }

    pub fn detach_service(&mut self) {
        self.service = None;
    }

    pub fn has_service(&self) -> bool {
        self.service.is_some()
    }

    /// Applies the latest selection change, if any.
    pub fn process<P: SelectionPort>(&mut self, port: &mut P) -> SelectionOutcome {
        let Some(change) = port.take_selection_change() else {
            return SelectionOutcome::Nothing;
        };
        let SelectionChange::Set { mimes } = change else {
            return SelectionOutcome::Cleared;
        };
        let Some(service) = self
            .service
            .as_ref()
            .filter(|service| service.history_capture_enabled())
        else {
            return SelectionOutcome::NotRecorded;
        };

        if selection_is_sensitive(mimes.iter().map(String::as_str)) {
            return SelectionOutcome::Sensitive;
        }
        let offered: Vec<ClipboardMimeType> = mimes
            .iter()
            .filter_map(|mime| ClipboardMimeType::new(mime.as_str()).ok())
            .collect();

        // Ask only for the types history keeps, and keep only those the owner
        // agreed to give: history drops a copy whose type fails to read.
        let mut obtained = Vec::new();
        for mime in history_capture_mime_types(&offered) {
            if let Ok(stream) = port.read_selection(mime.as_str()) {
                obtained.push((mime, stream));
            }
        }
        if obtained.is_empty() {
            return SelectionOutcome::NothingToRead;
        }
        let types: Vec<ClipboardMimeType> = obtained.iter().map(|(mime, _)| mime.clone()).collect();
        let source = Arc::new(SelectionStreamSource::new(obtained));
        match service.record_native_selection(source, &types) {
            Ok(()) => SelectionOutcome::Queued,
            Err(_) => SelectionOutcome::NothingToRead,
        }
    }
}
