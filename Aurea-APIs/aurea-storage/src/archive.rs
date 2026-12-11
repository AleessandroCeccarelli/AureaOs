// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Archive identity, configuration and durability intent.

use crate::{StorageError, StorageResult};

/// Opaque stable identifier; never a filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArchiveId(String);

impl ArchiveId {
    pub fn new(value: impl Into<String>) -> StorageResult<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 96
            && value.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
                    || byte == b'_'
            });
        if !valid {
            return Err(StorageError::InvalidArchiveId);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Requested persistence guarantee for committed transactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durability {
    /// Commit only after the backend's durable-commit operation succeeds.
    Durable,
    /// The caller explicitly accepts loss of recently committed data.
    Relaxed,
}

/// Configuration validated before an archive is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveConfig {
    pub schema_version: u32,
    pub durability: Durability,
    pub limits: crate::StorageLimits,
}

impl ArchiveConfig {
    pub fn validate(&self) -> StorageResult<()> {
        if self.schema_version == 0
            || self.limits.maximum_record_bytes == 0
            || self.limits.maximum_archive_bytes == 0
            || self.limits.maximum_scan_records == 0
        {
            return Err(StorageError::InvalidConfiguration);
        }
        Ok(())
    }
}
