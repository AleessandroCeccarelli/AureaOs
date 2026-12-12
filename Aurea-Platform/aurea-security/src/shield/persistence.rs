// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield persistence composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opens the dedicated Shield persistence archives through the shared
//! backend-neutral Storage contract.
//!
//! The service composition root supplies the concrete backend. This module
//! owns neither filesystem paths nor backend-specific configuration.

use std::sync::Arc;

use aurea_storage::StorageBackend;

use super::{
    ShieldAuditJournal, ShieldAuditJournalError, ShieldSettingsStore, ShieldSettingsStoreError,
};

/// Failure while opening the complete Shield persistence set.
#[derive(Debug)]
pub enum ShieldPersistenceError {
    Settings(ShieldSettingsStoreError),
    Audit(ShieldAuditJournalError),
}

impl std::fmt::Display for ShieldPersistenceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Settings(error) => {
                write!(formatter, "Shield settings initialization failed: {error}")
            }
            Self::Audit(error) => {
                write!(formatter, "Shield audit initialization failed: {error}")
            }
        }
    }
}

impl std::error::Error for ShieldPersistenceError {}

/// The complete persistent state required by the Shield service.
///
/// Settings and audit use separate archives and independent retention limits.
/// The journal is shared through `Arc` so trusted service components can record
/// into the same serialized writer.
pub struct ShieldPersistence {
    settings: ShieldSettingsStore,
    audit: Arc<ShieldAuditJournal>,
}

impl ShieldPersistence {
    /// Opens both dedicated archives using the supplied Storage backend.
    ///
    /// Startup fails if either archive cannot be opened or validated. The
    /// caller must not report Shield as operational after a partial open.
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, ShieldPersistenceError> {
        let settings =
            ShieldSettingsStore::open(backend).map_err(ShieldPersistenceError::Settings)?;
        let audit = ShieldAuditJournal::open(backend).map_err(ShieldPersistenceError::Audit)?;

        Ok(Self {
            settings,
            audit: Arc::new(audit),
        })
    }

    /// Splits initialized persistence into the controller and shared
    /// event-recorder parts expected by the service composition root.
    pub fn into_parts(self) -> (ShieldSettingsStore, Arc<ShieldAuditJournal>) {
        (self.settings, self.audit)
    }
}
