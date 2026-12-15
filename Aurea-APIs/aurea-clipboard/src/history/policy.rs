// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! History policy validation and platform safety limits.

use aurea_desktop_api::clipboard::{
    ClipboardContentClassification, ClipboardHistoryPolicy, MAX_CLIPBOARD_TRANSFER_BYTES,
};

/// Hard upper bound for retained entries, independent of user preferences.
pub const MAX_HISTORY_ENTRIES: u16 = 500;
/// Hard upper bound for a single retained representation.
pub const MAX_HISTORY_ENTRY_BYTES: u64 = MAX_CLIPBOARD_TRANSFER_BYTES;
/// Hard upper bound for retention, in seconds (30 days).
pub const MAX_HISTORY_RETENTION_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Validated policy used by the history engine.
///
/// Values are clamped once at the service boundary; storage adapters must still
/// enforce the resulting limits when applying writes and retention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EffectiveHistoryPolicy {
    pub(super) enabled: bool,
    pub(super) persist_across_restarts: bool,
    pub(super) maximum_entries: u16,
    pub(super) maximum_entry_bytes: u64,
    pub(super) retention_seconds: u64,
}

impl EffectiveHistoryPolicy {
    pub(super) fn from_user_policy(policy: ClipboardHistoryPolicy) -> Self {
        Self {
            enabled: policy.enabled,
            // Persistence without history enabled has no meaning and must not
            // accidentally activate storage during a later policy transition.
            persist_across_restarts: policy.enabled && policy.persist_across_restarts,
            maximum_entries: policy.maximum_entries.clamp(1, MAX_HISTORY_ENTRIES),
            maximum_entry_bytes: policy.maximum_entry_bytes.clamp(1, MAX_HISTORY_ENTRY_BYTES),
            retention_seconds: policy
                .retention_seconds
                .clamp(1, MAX_HISTORY_RETENTION_SECONDS),
        }
    }

    pub(super) fn permits_capture(
        self,
        classification: ClipboardContentClassification,
        content_bytes: u64,
    ) -> bool {
        self.enabled
            && classification == ClipboardContentClassification::General
            && content_bytes > 0
            && content_bytes <= self.maximum_entry_bytes
    }
}

#[cfg(test)]
#[path = "../../tests/unit/history_policy_tests.rs"]
mod tests;
