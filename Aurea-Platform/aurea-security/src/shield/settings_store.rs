// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shield preference persistence
// Copyright (C) 2026 Alessandro Ceccarelli

//! Persists Shield preferences through the shared Aurea Storage abstraction.
//!
//! This adapter owns only the Shield record format. It does not create a
//! private database, choose a filesystem path or expose backend-specific APIs.

use aurea_desktop_api::security::{ShieldProtectionProfile, ShieldProtectionSettings};
use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive, StorageBackend,
    StorageError, StorageLimits,
};

const ARCHIVE_ID: &str = "aurea-shield-settings";
const RECORD_KEY: &[u8] = b"protection-preferences";
const SCHEMA_VERSION: u32 = 1;
const RECORD_BYTES: u64 = 8;
const FORMAT_VERSION: u8 = 1;
const ENABLED_FLAG: u8 = 1;
const PROFILE_ESSENTIAL: u8 = 0;
const PROFILE_BALANCED: u8 = 1;
const PROFILE_ADVANCED: u8 = 2;

/// Failure while opening, reading or committing Shield preferences.
#[derive(Debug)]
pub enum ShieldSettingsStoreError {
    Storage(StorageError),
    InvalidRecord,
}

impl std::fmt::Display for ShieldSettingsStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => {
                write!(formatter, "Shield preference storage failed: {error:?}")
            }
            Self::InvalidRecord => formatter.write_str("Shield preference record is invalid"),
        }
    }
}

impl std::error::Error for ShieldSettingsStoreError {}

impl From<StorageError> for ShieldSettingsStoreError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Durable settings record backed by the shared Aurea Storage service.
pub struct ShieldSettingsStore {
    archive: Box<dyn StorageArchive>,
    settings: ShieldProtectionSettings,
}

impl ShieldSettingsStore {
    /// Opens the dedicated settings archive and loads the saved preference.
    ///
    /// Missing records use the product default (enabled/Balanced). A malformed
    /// record is rejected rather than silently resetting the user's choice.
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, ShieldSettingsStoreError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID)?;
        let config = ArchiveConfig {
            schema_version: SCHEMA_VERSION,
            durability: Durability::Durable,
            limits: StorageLimits {
                maximum_record_bytes: RECORD_BYTES,
                maximum_archive_bytes: 64 * 1024,
                maximum_scan_records: 8,
            },
        };
        let archive = backend.open_archive(&archive_id, config)?;
        let key = RecordKey::new(RECORD_KEY.to_vec())?;
        let settings = match archive.get(&key)? {
            Some(value) => decode(value.as_bytes())?,
            None => ShieldProtectionSettings::default_enabled(),
        };

        Ok(Self { archive, settings })
    }

    pub const fn settings(&self) -> ShieldProtectionSettings {
        self.settings
    }

    /// Commits the new preference durably before publishing it in memory.
    /// On storage failure, the previously active in-memory value is retained.
    pub fn set(
        &mut self,
        settings: ShieldProtectionSettings,
    ) -> Result<(), ShieldSettingsStoreError> {
        if self.settings == settings {
            return Ok(());
        }

        let key = RecordKey::new(RECORD_KEY.to_vec())?;
        let value = RecordValue::new(encode(settings).to_vec(), RECORD_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        // Durable transaction commit is the publication boundary. Avoid a
        // second flush that could report failure after the new value is
        // already committed, leaving persisted and in-memory state divergent.
        self.settings = settings;
        Ok(())
    }
}

fn encode(settings: ShieldProtectionSettings) -> [u8; 3] {
    let enabled = u8::from(settings.is_enabled()) * ENABLED_FLAG;
    let profile = match settings.profile() {
        ShieldProtectionProfile::Essential => PROFILE_ESSENTIAL,
        ShieldProtectionProfile::Balanced => PROFILE_BALANCED,
        ShieldProtectionProfile::Advanced => PROFILE_ADVANCED,
    };
    [FORMAT_VERSION, enabled, profile]
}

fn decode(bytes: &[u8]) -> Result<ShieldProtectionSettings, ShieldSettingsStoreError> {
    if bytes.len() != 3 || bytes[0] != FORMAT_VERSION || bytes[1] > ENABLED_FLAG {
        return Err(ShieldSettingsStoreError::InvalidRecord);
    }
    let profile = match bytes[2] {
        PROFILE_ESSENTIAL => ShieldProtectionProfile::Essential,
        PROFILE_BALANCED => ShieldProtectionProfile::Balanced,
        PROFILE_ADVANCED => ShieldProtectionProfile::Advanced,
        _ => return Err(ShieldSettingsStoreError::InvalidRecord),
    };
    Ok(ShieldProtectionSettings::new(
        bytes[1] == ENABLED_FLAG,
        profile,
    ))
}
