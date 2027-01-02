// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield platform adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private platform adapters for Aurea Shield preferences and lifecycle.

mod audit_journal;
mod controller;
mod health;
mod persistence;
mod settings_store;
mod service;
mod systemd;

pub use audit_journal::{ShieldAuditJournal, ShieldAuditJournalError};
pub use controller::{ShieldProtectionController, ShieldProtectionEventRecorder, ShieldRuntime};
pub use health::{
    ShieldDependency, ShieldDependencyEventRecorder, ShieldDependencyHealth,
    ShieldDependencyHealthMonitor,
};
pub use persistence::{ShieldPersistence, ShieldPersistenceError};
pub use settings_store::{ShieldSettingsStore, ShieldSettingsStoreError};
pub use service::ShieldService;
pub use systemd::{ShieldRuntimeConnectionError, SystemdShieldRuntime};
