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
/// Maximum number of recent Clipboard History metadata records retained for paging.
pub const MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES: usize = 500;
/// Number of Clipboard History rows visible in one panel page.
pub const CLIPBOARD_HISTORY_PAGE_SIZE: usize = 8;
/// Maximum number of Unicode scalar values shown in a row preview.
pub const MAX_CLIPBOARD_HISTORY_PREVIEW_CHARACTERS: usize = 52;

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
                .filter_map(|character| {
                    if character.is_control() {
                        character.is_whitespace().then_some(' ')
                    } else {
                        Some(character)
                    }
                })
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
    /// Whether session-only history capture is currently enabled.
    pub history_enabled: bool,
    /// Maximum number of entries retained by the active Shell policy.
    pub maximum_entries: u16,
    /// Retention period in seconds for the active Shell policy.
    pub retention_seconds: u64,
}

/// Shared Shell-to-compositor projection for Clipboard History.
#[derive(Clone, Default)]
pub struct ClipboardHistoryController {
    entries: Arc<RwLock<Vec<ClipboardHistoryPresentationEntry>>>,
    revision: Arc<AtomicU64>,
    settings: Arc<RwLock<(bool, u16, u64)>>,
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

    /// Publishes the active, non-persistent history preferences to the compositor.
    pub fn set_settings(&self, enabled: bool, maximum_entries: u16, retention_seconds: u64) -> bool {
        let settings = (enabled, maximum_entries.clamp(1, 500), retention_seconds);
        let mut current = self.settings.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == settings {
            return false;
        }
        *current = settings;
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Returns an owned, bounded snapshot suitable for a render pass.
    pub fn snapshot(&self) -> ClipboardHistoryPresentation {
        let (history_enabled, maximum_entries, retention_seconds) =
            *self.settings.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        ClipboardHistoryPresentation {
            revision: self.revision.load(Ordering::Acquire),
            entries: self.entries.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
            history_enabled,
            maximum_entries,
            retention_seconds,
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
    fn presentation_retains_multiple_pages_without_exceeding_the_metadata_bound() {
        let controller = ClipboardHistoryController::default();
        let entries = (0..(CLIPBOARD_HISTORY_PAGE_SIZE as u64 + 4))
            .map(|id| ClipboardHistoryPresentationEntry {
                id,
                created_at_unix_millis: id,
                mime_types: vec!["text/plain".to_owned()],
                content_bytes: 1,
                text_preview: None,
            })
            .collect();
        controller.set_entries(entries);
        let snapshot = controller.snapshot();
        assert_eq!(snapshot.entries.len(), CLIPBOARD_HISTORY_PAGE_SIZE + 4);
        assert!(snapshot.entries.len() <= MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES);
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

    #[test]
    fn presentation_filters_invalid_mime_metadata_and_bounds_the_list() {
        let controller = ClipboardHistoryController::default();
        let mime_types = vec![
            String::new(),
            "x".repeat(256),
            "text/plain".to_owned(),
            "text/html".to_owned(),
            "application/json".to_owned(),
            "image/png".to_owned(),
            "image/jpeg".to_owned(),
            "application/pdf".to_owned(),
            "text/uri-list".to_owned(),
            "application/octet-stream".to_owned(),
            "application/xml".to_owned(),
        ];

        controller.set_entries(vec![ClipboardHistoryPresentationEntry {
            id: 9,
            created_at_unix_millis: 90,
            mime_types,
            content_bytes: 4096,
            text_preview: None,
        }]);

        let snapshot = controller.snapshot();
        assert_eq!(
            snapshot.entries[0].mime_types,
            vec![
                "text/plain",
                "text/html",
                "application/json",
                "image/png",
                "image/jpeg",
                "application/pdf",
            ]
        );
    }

    #[test]
    fn presentation_preview_removes_control_characters_before_rendering() {
        let controller = ClipboardHistoryController::default();
        controller.set_entries(vec![ClipboardHistoryPresentationEntry {
            id: 10,
            created_at_unix_millis: 100,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 12,
            text_preview: Some("first\nsecond\tthird\u{0007}".to_owned()),
        }]);

        assert_eq!(
            controller.snapshot().entries[0].text_preview.as_deref(),
            Some("first second third")
        );
    }

    #[test]
    fn preview_sanitization_preserves_word_separation_and_removes_non_whitespace_controls() {
        let sanitized = ClipboardHistoryPresentationEntry {
            id: 11,
            created_at_unix_millis: 110,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 24,
            text_preview: Some("alpha\u{0000}beta\r\ngamma\u{0007}delta".to_owned()),
        }
        .sanitized();

        assert_eq!(
            sanitized.text_preview.as_deref(),
            Some("alphabeta  gammadelta")
        );
        assert!(!sanitized
            .text_preview
            .as_deref()
            .unwrap()
            .chars()
            .any(char::is_control));
    }

    #[test]
    fn previously_captured_frame_snapshot_is_immutable() {
        let controller = ClipboardHistoryController::default();
        let first = ClipboardHistoryPresentationEntry {
            id: 1,
            created_at_unix_millis: 1,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 5,
            text_preview: Some("first".to_owned()),
        };
        controller.set_entries(vec![first]);

        let frame_snapshot = controller.snapshot();
        controller.set_entries(vec![ClipboardHistoryPresentationEntry {
            id: 2,
            created_at_unix_millis: 2,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 6,
            text_preview: Some("second".to_owned()),
        }]);

        assert_eq!(frame_snapshot.entries[0].id, 1);
        assert_eq!(
            frame_snapshot.entries[0].text_preview.as_deref(),
            Some("first")
        );
        assert_eq!(controller.snapshot().entries[0].id, 2);
    }

    #[test]
    fn settings_projection_publishes_only_bounded_session_preferences() {
        let controller = ClipboardHistoryController::default();
        assert!(controller.set_settings(false, 0, 604_800));
        assert!(controller.set_settings(true, u16::MAX, 86_400));
        let snapshot = controller.snapshot();
        assert!(snapshot.history_enabled);
        assert_eq!(snapshot.maximum_entries, 500);
        assert_eq!(snapshot.retention_seconds, 86_400);
        let revision = snapshot.revision;
        assert!(!controller.set_settings(true, u16::MAX, 86_400));
        assert_eq!(controller.snapshot().revision, revision);
    }

}

/// Explicit actions exposed by the Clipboard section of System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipboardHistorySettingsAction {
    SetEnabled(bool),
    SetMaximumEntries(u16),
    SetRetentionSeconds(u64),
}
