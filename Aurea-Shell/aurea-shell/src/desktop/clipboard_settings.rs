// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! User-facing Clipboard History preferences owned by System Settings.

use aurea_desktop_api::clipboard::ClipboardHistoryPolicy;

/// User-selectable retention period for session Clipboard History.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardHistoryRetention {
    OneDay,
    #[default]
    SevenDays,
    ThirtyDays,
}

impl ClipboardHistoryRetention {
    pub const fn seconds(self) -> u64 {
        match self {
            Self::OneDay => 24 * 60 * 60,
            Self::SevenDays => 7 * 24 * 60 * 60,
            Self::ThirtyDays => 30 * 24 * 60 * 60,
        }
    }
}

/// Shell-side settings model. Persistent history is deliberately not exposed
/// until a durable backend has been approved and connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardHistorySettings {
    enabled: bool,
    maximum_entries: u16,
    retention: ClipboardHistoryRetention,
}

impl Default for ClipboardHistorySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            maximum_entries: 100,
            retention: ClipboardHistoryRetention::SevenDays,
        }
    }
}

impl ClipboardHistorySettings {
    pub const MAXIMUM_ENTRIES: u16 = 500;

    pub const fn enabled(self) -> bool {
        self.enabled
    }

    pub const fn maximum_entries(self) -> u16 {
        self.maximum_entries
    }

    pub const fn retention(self) -> ClipboardHistoryRetention {
        self.retention
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_maximum_entries(&mut self, maximum_entries: u16) {
        self.maximum_entries = maximum_entries.clamp(1, Self::MAXIMUM_ENTRIES);
    }

    pub fn set_retention(&mut self, retention: ClipboardHistoryRetention) {
        self.retention = retention;
    }

    /// Converts the visible preferences into a session-only service policy.
    /// No user setting can accidentally turn on persistent storage.
    pub const fn service_policy(self) -> ClipboardHistoryPolicy {
        ClipboardHistoryPolicy {
            enabled: self.enabled,
            persist_across_restarts: false,
            maximum_entries: self.maximum_entries,
            maximum_entry_bytes: 16 * 1024 * 1024,
            retention_seconds: self.retention.seconds(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_disabled_by_default_and_never_persistent() {
        let settings = ClipboardHistorySettings::default();
        assert!(!settings.enabled());
        assert!(!settings.service_policy().persist_across_restarts);
    }

    #[test]
    fn entry_limit_is_clamped_to_platform_ceiling() {
        let mut settings = ClipboardHistorySettings::default();
        settings.set_maximum_entries(u16::MAX);
        assert_eq!(settings.maximum_entries(), ClipboardHistorySettings::MAXIMUM_ENTRIES);
    }

    #[test]
    fn retention_maps_to_exact_supported_periods() {
        assert_eq!(ClipboardHistoryRetention::OneDay.seconds(), 86_400);
        assert_eq!(ClipboardHistoryRetention::SevenDays.seconds(), 604_800);
        assert_eq!(ClipboardHistoryRetention::ThirtyDays.seconds(), 2_592_000);
    }
}
