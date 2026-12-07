// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission grant repository contract
// Copyright (C) 2026 Alessandro Ceccarelli

//! Storage boundary for permission grants.
//!
//! Implementations belong to the trusted broker service. This contract does
//! not select a database, encryption format, file location or transaction
//! strategy and must never be implemented by an untrusted application.

use super::{
    ApplicationId, ApplicationCapability, PermissionGrantId, PermissionGrantRecord,
};

/// Persistence operations required by a permission broker.
///
/// Every operation is scoped to an authenticated application identity. A
/// repository implementation must enforce the scope in its query itself,
/// rather than relying on callers to filter returned records.
pub trait GrantRepository: Send + Sync {
    /// Returns active and historical grants owned by the application.
    fn list_for_application(
        &self,
        application_id: &ApplicationId,
    ) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError>;

    /// Finds one grant only if it belongs to the supplied application.
    fn find_for_application(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
    ) -> Result<Option<PermissionGrantRecord>, GrantRepositoryError>;

    /// Stores a newly issued grant or updates broker-owned grant metadata.
    fn store(
        &self,
        record: PermissionGrantRecord,
    ) -> Result<(), GrantRepositoryError>;

    /// Marks a grant revoked; implementations must preserve its audit record.
    fn revoke(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
        revoked_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError>;

    /// Removes session-scoped grants belonging to a completed session.
    fn remove_session_grants(
        &self,
        application_id: &ApplicationId,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError>;

    /// Checks whether an application currently has a usable grant for a
    /// capability. Implementations must account for expiry, revocation and
    /// exact session binding (persistent grants have no session binding).
    fn has_active_grant(
        &self,
        application_id: &ApplicationId,
        capability: ApplicationCapability,
        session_id: Option<&str>,
        now_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError>;
}

/// Failures from the broker's grant storage adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantRepositoryError {
    Unavailable,
    CorruptRecord,
    TransactionFailed,
    PermissionDenied,
}
