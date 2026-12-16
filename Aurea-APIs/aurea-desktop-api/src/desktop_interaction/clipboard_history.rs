// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, payload-free Clipboard History presentation shared with the compositor.

use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};

/// Maximum number of recent Clipboard History rows presented by the desktop.
/// Maximum number of recent Clipboard History metadata records retained for scrolling.
pub const MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES: usize = 500;
/// Number of Clipboard History rows visible in the scroll viewport.
pub const CLIPBOARD_HISTORY_VISIBLE_ROWS: usize = 8;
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
    /// Returns true when the entry carries a file-manager selection payload.
    pub fn contains_file_list(&self) -> bool {
        self.mime_types.iter().any(|mime| {
            let mime = mime.split(';').next().unwrap_or(mime).trim();
            mime.eq_ignore_ascii_case("text/uri-list")
                || mime.eq_ignore_ascii_case("x-special/gnome-copied-files")
        })
    }

    /// Selects the most useful representation when the user restores an entry.
    /// File-manager payloads take precedence over their accompanying plain-text
    /// fallback so Paste restores files rather than a textual URI listing.
    pub fn preferred_restore_mime_type(&self) -> Option<&str> {
        const PREFERRED: [&str; 4] = [
            "x-special/gnome-copied-files",
            "text/uri-list",
            "text/plain;charset=utf-8",
            "text/plain",
        ];

        PREFERRED
            .iter()
            .find_map(|preferred| {
                self.mime_types.iter().find(|mime| {
                    let candidate = mime.split(';').next().unwrap_or(mime).trim();
                    if preferred.eq_ignore_ascii_case("text/plain;charset=utf-8") {
                        mime.eq_ignore_ascii_case(preferred)
                    } else {
                        candidate.eq_ignore_ascii_case(preferred)
                    }
                })
            })
            .map(String::as_str)
            .or_else(|| self.mime_types.first().map(String::as_str))
    }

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
    /// First metadata row shown in the scroll viewport.
    pub scroll_offset: usize,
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
    scroll_offset: Arc<AtomicUsize>,
    axis_remainder_milli: Arc<Mutex<i64>>,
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
        let maximum_offset = current.len().saturating_sub(CLIPBOARD_HISTORY_VISIBLE_ROWS);
        let previous_offset = self.scroll_offset.load(Ordering::Acquire);
        let clamped_offset = previous_offset.min(maximum_offset);
        if clamped_offset != previous_offset {
            self.scroll_offset.store(clamped_offset, Ordering::Release);
        }
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Moves the visible history window by a signed number of rows.
    /// Positive values scroll toward older entries; negative values return toward the newest.
    pub fn scroll_by(&self, rows: isize) -> bool {
        let entries = self.entries.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let maximum_offset = entries.len().saturating_sub(CLIPBOARD_HISTORY_VISIBLE_ROWS);
        let current = self.scroll_offset.load(Ordering::Acquire).min(maximum_offset);
        let next = if rows >= 0 {
            current.saturating_add(rows as usize).min(maximum_offset)
        } else {
            current.saturating_sub(rows.unsigned_abs())
        };
        if current == next {
            return false;
        }
        self.scroll_offset.store(next, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Moves the history viewport directly to a bounded absolute row offset.
    pub fn scroll_to_offset(&self, offset: usize) -> bool {
        let entries = self.entries.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let maximum_offset = entries.len().saturating_sub(CLIPBOARD_HISTORY_VISIBLE_ROWS);
        let next = offset.min(maximum_offset);
        let current = self.scroll_offset.load(Ordering::Acquire);
        if current == next {
            return false;
        }
        self.scroll_offset.store(next, Ordering::Release);
        *self.axis_remainder_milli
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = 0;
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Accumulates high-resolution vertical axis movement before advancing a row.
    ///
    /// The compositor reports logical axis deltas, which may be fractional for
    /// touchpads. Nine logical pixels correspond to one history row. The
    /// fractional remainder is retained across events and discarded at either
    /// end of the list so reversing direction responds immediately.
    pub fn scroll_by_axis(&self, delta: f64) -> bool {
        if !delta.is_finite() || delta == 0.0 {
            return false;
        }

        const UNITS_PER_PIXEL: f64 = 1_000.0;
        const ROW_THRESHOLD: i64 = 9_000;
        let bounded_delta = delta.clamp(-1_000_000.0, 1_000_000.0);
        let delta_milli = (bounded_delta * UNITS_PER_PIXEL).round() as i64;
        if delta_milli == 0 {
            return false;
        }

        let rows = {
            let mut remainder = self.axis_remainder_milli
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let accumulated = remainder.saturating_add(delta_milli);
            let rows = accumulated / ROW_THRESHOLD;
            *remainder = accumulated % ROW_THRESHOLD;
            rows
        };

        if rows == 0 {
            return false;
        }

        let moved = self.scroll_by(rows.clamp(isize::MIN as i64, isize::MAX as i64) as isize);
        if !moved {
            *self.axis_remainder_milli
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = 0;
        }
        moved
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
            scroll_offset: self.scroll_offset.load(Ordering::Acquire),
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
    fn file_list_restore_prefers_file_manager_payload_over_plain_text() {
        let entry = ClipboardHistoryPresentationEntry {
            id: 1,
            created_at_unix_millis: 1,
            mime_types: vec![
                "text/plain;charset=utf-8".to_owned(),
                "text/uri-list".to_owned(),
                "x-special/gnome-copied-files".to_owned(),
            ],
            content_bytes: 64,
            text_preview: None,
        };

        assert!(entry.contains_file_list());
        assert_eq!(
            entry.preferred_restore_mime_type(),
            Some("x-special/gnome-copied-files")
        );
    }

    #[test]
    fn uri_list_restore_precedes_plain_text_and_is_case_insensitive() {
        let entry = ClipboardHistoryPresentationEntry {
            id: 2,
            created_at_unix_millis: 2,
            mime_types: vec![
                "text/plain".to_owned(),
                "Text/Uri-List".to_owned(),
            ],
            content_bytes: 32,
            text_preview: None,
        };

        assert!(entry.contains_file_list());
        assert_eq!(entry.preferred_restore_mime_type(), Some("Text/Uri-List"));
    }

    #[test]
    fn ordinary_text_restore_remains_preferred_without_file_list() {
        let entry = ClipboardHistoryPresentationEntry {
            id: 3,
            created_at_unix_millis: 3,
            mime_types: vec![
                "image/png".to_owned(),
                "text/plain;charset=utf-8".to_owned(),
            ],
            content_bytes: 16,
            text_preview: None,
        };

        assert!(!entry.contains_file_list());
        assert_eq!(
            entry.preferred_restore_mime_type(),
            Some("text/plain;charset=utf-8")
        );
    }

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
    fn presentation_retains_scrolled_history_without_exceeding_the_metadata_bound() {
        let controller = ClipboardHistoryController::default();
        let entries = (0..(CLIPBOARD_HISTORY_VISIBLE_ROWS as u64 + 4))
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
        assert_eq!(snapshot.entries.len(), CLIPBOARD_HISTORY_VISIBLE_ROWS + 4);
        assert!(snapshot.entries.len() <= MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES);
    }

    #[test]
    fn scroll_window_moves_and_clamps_when_history_changes() {
        let controller = ClipboardHistoryController::default();
        let make_entry = |id| ClipboardHistoryPresentationEntry {
            id,
            created_at_unix_millis: id,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: None,
        };
        controller.set_entries((0..12).map(make_entry).collect());
        assert!(controller.scroll_by(3));
        assert_eq!(controller.snapshot().scroll_offset, 3);
        assert!(controller.scroll_by(100));
        assert_eq!(controller.snapshot().scroll_offset, 4);
        assert!(!controller.scroll_by(1));
        assert!(controller.scroll_by(-2));
        assert_eq!(controller.snapshot().scroll_offset, 2);
        controller.set_entries((0..5).map(make_entry).collect());
        assert_eq!(controller.snapshot().scroll_offset, 0);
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

    #[test]
    fn direct_scroll_offset_is_bounded_and_resets_fractional_motion() {
        let controller = ClipboardHistoryController::default();
        let make_entry = |id| ClipboardHistoryPresentationEntry {
            id,
            created_at_unix_millis: id,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: None,
        };
        controller.set_entries((0..20).map(make_entry).collect());
        assert!(!controller.scroll_by_axis(4.0));
        assert!(controller.scroll_to_offset(7));
        assert_eq!(controller.snapshot().scroll_offset, 7);
        assert!(!controller.scroll_by_axis(4.0));
        assert!(controller.scroll_to_offset(usize::MAX));
        assert_eq!(controller.snapshot().scroll_offset, 12);
    }

    #[test]
    fn fractional_axis_deltas_accumulate_until_one_row() {
        let controller = ClipboardHistoryController::default();
        let make_entry = |id| ClipboardHistoryPresentationEntry {
            id,
            created_at_unix_millis: id,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: None,
        };
        controller.set_entries((0..12).map(make_entry).collect());
        assert!(!controller.scroll_by_axis(2.5));
        assert!(!controller.scroll_by_axis(2.5));
        assert!(!controller.scroll_by_axis(3.0));
        assert!(controller.scroll_by_axis(1.0));
        assert_eq!(controller.snapshot().scroll_offset, 1);
    }

    #[test]
    fn opposite_axis_motion_cancels_fractional_remainder() {
        let controller = ClipboardHistoryController::default();
        let make_entry = |id| ClipboardHistoryPresentationEntry {
            id,
            created_at_unix_millis: id,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: None,
        };
        controller.set_entries((0..12).map(make_entry).collect());
        assert!(!controller.scroll_by_axis(5.0));
        assert!(!controller.scroll_by_axis(-5.0));
        assert!(!controller.scroll_by_axis(4.0));
        assert_eq!(controller.snapshot().scroll_offset, 0);
    }

    #[test]
    fn axis_remainder_is_cleared_at_history_boundaries() {
        let controller = ClipboardHistoryController::default();
        let make_entry = |id| ClipboardHistoryPresentationEntry {
            id,
            created_at_unix_millis: id,
            mime_types: vec!["text/plain".to_owned()],
            content_bytes: 1,
            text_preview: None,
        };
        controller.set_entries((0..9).map(make_entry).collect());
        assert!(!controller.scroll_by_axis(8.0));
        assert!(!controller.scroll_by_axis(2.0));
        assert!(!controller.scroll_by_axis(8.0));
        assert!(!controller.scroll_by_axis(-8.0));
        assert_eq!(controller.snapshot().scroll_offset, 0);
    }

}

/// Explicit actions exposed by the Clipboard section of System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipboardHistorySettingsAction {
    SetEnabled(bool),
    SetMaximumEntries(u16),
    SetRetentionSeconds(u64),
}
