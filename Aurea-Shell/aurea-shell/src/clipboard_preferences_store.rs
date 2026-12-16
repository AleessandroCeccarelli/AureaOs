// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable, versioned storage for Clipboard History preferences only.
//!
//! Clipboard payloads and representations never enter this archive. The
//! persisted record contains only the user's enablement, count and retention
//! choices; the service policy is reconstructed with persistence disabled.

use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive,
    StorageBackend, StorageError, StorageLimits,
};

use crate::desktop::{ClipboardHistoryRetention, ClipboardHistorySettings};

const ARCHIVE_ID: &str = "aurea-clipboard-preferences";
const RECORD_KEY: &[u8] = b"history-settings";
const SCHEMA_VERSION: u32 = 1;
const FORMAT_VERSION: u8 = 1;
const RECORD_BYTES: u64 = 5;
const MAXIMUM_ARCHIVE_BYTES: u64 = 16 * 1024;

/// Failure while opening, validating or committing Clipboard preferences.
#[derive(Debug)]
pub enum ClipboardPreferencesStoreError {
    Storage(StorageError),
    InvalidRecord,
}

impl std::fmt::Display for ClipboardPreferencesStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "Clipboard preferences storage failed: {error:?}"),
            Self::InvalidRecord => formatter.write_str("Clipboard preferences record is invalid"),
        }
    }
}

impl std::error::Error for ClipboardPreferencesStoreError {}

impl From<StorageError> for ClipboardPreferencesStoreError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Dedicated durable store for the three non-content Clipboard preferences.
pub struct ClipboardPreferencesStore {
    archive: Box<dyn StorageArchive>,
    settings: ClipboardHistorySettings,
}

impl ClipboardPreferencesStore {
    /// Opens the versioned preferences archive. Missing data uses privacy-safe
    /// defaults; malformed or unsupported records fail rather than resetting
    /// the user's explicit choices.
    pub fn open(
        backend: &dyn StorageBackend,
    ) -> Result<Self, ClipboardPreferencesStoreError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID)?;
        let config = ArchiveConfig {
            schema_version: SCHEMA_VERSION,
            durability: Durability::Durable,
            limits: StorageLimits {
                maximum_record_bytes: RECORD_BYTES,
                maximum_archive_bytes: MAXIMUM_ARCHIVE_BYTES,
                maximum_scan_records: 4,
            },
        };
        let archive = backend.open_archive(&archive_id, config)?;
        let key = RecordKey::new(RECORD_KEY.to_vec())?;
        let settings = match archive.get(&key)? {
            Some(value) => decode(value.as_bytes())?,
            None => ClipboardHistorySettings::default(),
        };
        Ok(Self { archive, settings })
    }

    pub const fn settings(&self) -> ClipboardHistorySettings {
        self.settings
    }

    /// Durably commits preferences before updating the in-memory snapshot.
    /// This record deliberately has no field capable of enabling content
    /// persistence; callers always reconstruct a session-only service policy.
    pub fn save(
        &mut self,
        settings: ClipboardHistorySettings,
    ) -> Result<(), ClipboardPreferencesStoreError> {
        if self.settings == settings {
            return Ok(());
        }
        let key = RecordKey::new(RECORD_KEY.to_vec())?;
        let value = RecordValue::new(encode(settings).to_vec(), RECORD_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        self.archive.flush()?;
        self.settings = settings;
        Ok(())
    }
}

fn encode(settings: ClipboardHistorySettings) -> [u8; 5] {
    let retention = match settings.retention() {
        ClipboardHistoryRetention::OneDay => 0,
        ClipboardHistoryRetention::SevenDays => 1,
        ClipboardHistoryRetention::ThirtyDays => 2,
    };
    let maximum = settings.maximum_entries().to_be_bytes();
    [
        FORMAT_VERSION,
        u8::from(settings.enabled()),
        maximum[0],
        maximum[1],
        retention,
    ]
}

fn decode(bytes: &[u8]) -> Result<ClipboardHistorySettings, ClipboardPreferencesStoreError> {
    if bytes.len() != RECORD_BYTES as usize
        || bytes[0] != FORMAT_VERSION
        || bytes[1] > 1
    {
        return Err(ClipboardPreferencesStoreError::InvalidRecord);
    }
    let maximum = u16::from_be_bytes([bytes[2], bytes[3]]);
    if !(1..=ClipboardHistorySettings::MAXIMUM_ENTRIES).contains(&maximum) {
        return Err(ClipboardPreferencesStoreError::InvalidRecord);
    }
    let retention = match bytes[4] {
        0 => ClipboardHistoryRetention::OneDay,
        1 => ClipboardHistoryRetention::SevenDays,
        2 => ClipboardHistoryRetention::ThirtyDays,
        _ => return Err(ClipboardPreferencesStoreError::InvalidRecord),
    };
    let mut settings = ClipboardHistorySettings::default();
    settings.set_enabled(bytes[1] == 1);
    settings.set_maximum_entries(maximum);
    settings.set_retention(retention);
    Ok(settings)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_without_content_persistence_fields() {
        let mut settings = ClipboardHistorySettings::default();
        settings.set_enabled(true);
        settings.set_maximum_entries(250);
        settings.set_retention(ClipboardHistoryRetention::ThirtyDays);

        let decoded = decode(&encode(settings)).expect("valid preferences decode");
        assert_eq!(decoded, settings);
        assert!(!decoded.service_policy().persist_across_restarts);
    }

    #[test]
    fn missing_preference_record_uses_disabled_defaults() {
        let settings = ClipboardHistorySettings::default();
        assert!(!settings.enabled());
        assert_eq!(settings.maximum_entries(), 100);
        assert_eq!(settings.retention(), ClipboardHistoryRetention::SevenDays);
        assert!(!settings.service_policy().persist_across_restarts);
    }

    #[test]
    fn malformed_or_unsupported_records_are_rejected() {
        for bytes in [
            vec![],
            vec![FORMAT_VERSION, 2, 0, 100, 1],
            vec![FORMAT_VERSION, 0, 0, 0, 1],
            vec![FORMAT_VERSION, 0, 1, 245, 1],
            vec![FORMAT_VERSION, 0, 0, 100, 3],
            vec![FORMAT_VERSION + 1, 0, 0, 100, 1],
        ] {
            assert!(matches!(
                decode(&bytes),
                Err(ClipboardPreferencesStoreError::InvalidRecord)
            ));
        }
    }
}
