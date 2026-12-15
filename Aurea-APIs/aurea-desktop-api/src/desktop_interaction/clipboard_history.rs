// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, payload-free Clipboard History presentation shared with the compositor.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

/// Maximum number of recent Clipboard History rows presented by the desktop.
pub const MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES: usize = 8;
/// Maximum number of Unicode scalar values shown in a row preview.
pub const MAX_CLIPBOARD_HISTORY_PREVIEW_CHARACTERS: usize = 112;

/// One safe-to-display history record. It never contains clipboard payload bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardHistoryPresentationEntry {
    pub id: u64,
    pub created_at_unix_millis: u64,
    pub mime_types: Vec<String>,
    pub content_bytes: u64,
    pub text_preview: Option<String>,
}

impl ClipboardHistoryPresentationEntry {
    /// Sanitizes service metadata before it crosses into compositor presentation.
    pub fn sanitized(mut self) -> Self {
        self.mime_types.truncate(8);
        self.mime_types.retain(|mime| !mime.is_empty() && mime.len() <= 255);
        self.text_preview = self.text_preview.map(|preview| {
            preview
                .chars()
                .filter(|character| !character.is_control() || *character == ' ')
                .take(MAX_CLIPBOARD_HISTORY_PREVIEW_CHARACTERS)
                .collect()
        });
        self
    }
}

/// Immutable metadata snapshot consumed by one compositor frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardHistoryPresentation {
    pub revision: u64,
    pub entries: Vec<ClipboardHistoryPresentationEntry>,
}

/// Shared Shell-to-compositor projection for Clipboard History.
#[derive(Clone, Default)]
pub struct ClipboardHistoryController {
    entries: Arc<RwLock<Vec<ClipboardHistoryPresentationEntry>>>,
    revision: Arc<AtomicU64>,
}

impl ClipboardHistoryController {
    /// Publishes recent metadata, excluding every clipboard payload and source handle.
    pub fn set_entries(&self, entries: Vec<ClipboardHistoryPresentationEntry>) -> bool {
        let entries: Vec<_> = entries
            .into_iter()
            .take(MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES)
            .map(ClipboardHistoryPresentationEntry::sanitized)
            .collect();
        let mut current = self.entries.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == entries {
            return false;
        }
        *current = entries;
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Returns an owned, bounded snapshot suitable for a render pass.
    pub fn snapshot(&self) -> ClipboardHistoryPresentation {
        ClipboardHistoryPresentation {
            revision: self.revision.load(Ordering::Acquire),
            entries: self.entries.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentation_is_bounded_and_sanitizes_preview() {
        let controller = ClipboardHistoryController::default();
        let preview = format!("{}\n{}", "x".repeat(120), "hidden");
        assert!(controller.set_entries(vec![ClipboardHistoryPresentationEntry {
            id: 7,
            created_at_unix_millis: 10,
            mime_types: vec!["text/plain;charset=utf-8".to_owned()],
            content_bytes: 999,
            text_preview: Some(preview),
        }]));
        let snapshot = controller.snapshot();
        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(
            snapshot.entries[0].text_preview.as_deref().unwrap().len(),
            MAX_CLIPBOARD_HISTORY_PREVIEW_CHARACTERS
        );
        assert_eq!(snapshot.entries[0].id, 7);
    }

    #[test]
    fn presentation_keeps_only_the_most_recent_eight_entries() {
        let controller = ClipboardHistoryController::default();
        let entries = (0..12)
            .map(|id| ClipboardHistoryPresentationEntry {
                id,
                created_at_unix_millis: id,
                mime_types: vec!["text/plain".to_owned()],
                content_bytes: 1,
                text_preview: None,
            })
            .collect();
        controller.set_entries(entries);
        assert_eq!(
            controller.snapshot().entries.len(),
            MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES
        );
    }

    #[test]
    fn unchanged_snapshot_does_not_advance_revision() {
        let controller = ClipboardHistoryController::default();
        let entry = ClipboardHistoryPresentationEntry {
            id: 1,
            created_at_unix_millis: 1,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: Some("hello".to_owned()),
        };
        assert!(controller.set_entries(vec![entry.clone()]));
        let revision = controller.snapshot().revision;
        assert!(!controller.set_entries(vec![entry]));
        assert_eq!(controller.snapshot().revision, revision);
    }
}
