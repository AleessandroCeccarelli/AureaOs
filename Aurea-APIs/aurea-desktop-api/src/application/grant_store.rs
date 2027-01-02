// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission grant repository contract
// Copyright (C) 2026 Alessandro Ceccarelli

//! Storage boundary for permission grants.
//!
//! Implementations belong to the trusted broker service. This contract does
//! not select a database, encryption format, file location or transaction
//! strategy and must never be implemented by an untrusted application.

use super::{ApplicationCapability, ApplicationId, PermissionGrantId, PermissionGrantRecord};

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

    /// Returns every grant for trusted system administration only.
    /// Implementations must validate every record and enforce the global scan bound.
    fn list_all(&self) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError>;

    /// Finds one grant only if it belongs to the supplied application.
    fn find_for_application(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
    ) -> Result<Option<PermissionGrantRecord>, GrantRepositoryError>;

    /// Stores a newly issued grant without replacing an existing grant ID.
    /// Implementations must make the absence check and insertion atomic.
    /// Stores a newly issued grant only while the authenticated issuing session
    /// remains active. The session check and insertion must be atomic, including
    /// for persistent grants whose record itself has no session binding.
    fn store(
        &self,
        record: PermissionGrantRecord,
        issuing_session_id: &str,
    ) -> Result<(), GrantRepositoryError>;

    /// Marks a grant revoked; implementations must preserve its audit record.
    fn revoke(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
        revoked_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError>;

    /// Removes session-scoped grants for this application and session.
    ///
    /// This is application-scoped cleanup only: it does not mark the login
    /// session ended and does not close grant issuance for other applications.
    /// Use remove_all_session_grants for trusted global session teardown.
    fn remove_session_grants(
        &self,
        application_id: &ApplicationId,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError>;

    /// Removes every session-scoped grant bound to one ended login session.
    /// This operation is reserved for trusted session-lifecycle administration;
    /// application-facing broker calls must never expose it.
    fn remove_all_session_grants(
        &self,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError>;

    /// Checks whether the authenticated login session is still eligible
    /// to perform broker operations. Ended sessions must remain closed even
    /// when they have persistent grants.
    fn is_session_active(&self, session_id: &str) -> Result<bool, GrantRepositoryError>;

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

/// Process-local repository for broker development and isolated sessions.
///
/// This adapter is deliberately **not durable**: grants disappear when the
/// process exits and are not shared between broker instances. It is useful for
/// wiring the service and exercising its lifecycle before a persistent,
/// transactional backend is selected. Production session services must use a
/// durable repository with restrictive ownership and atomic transactions.
#[derive(Debug, Default)]
pub struct InMemoryGrantRepository {
    records: std::sync::Mutex<std::collections::HashMap<u128, PermissionGrantRecord>>,
    ended_sessions: std::sync::Mutex<std::collections::HashSet<String>>,
}

impl InMemoryGrantRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(
        &self,
    ) -> Result<
        std::sync::MutexGuard<'_, std::collections::HashMap<u128, PermissionGrantRecord>>,
        GrantRepositoryError,
    > {
        self.records
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)
    }
}

impl GrantRepository for InMemoryGrantRepository {
    fn list_all(&self) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError> {
        let records = self.lock()?;
        let mut result: Vec<_> = records.values().cloned().collect();
        result.sort_by(|left, right| {
            left.application_id
                .as_str()
                .cmp(right.application_id.as_str())
                .then_with(|| left.created_unix_seconds.cmp(&right.created_unix_seconds))
                .then_with(|| left.id.as_u128().cmp(&right.id.as_u128()))
        });
        Ok(result)
    }

    fn list_for_application(
        &self,
        application_id: &ApplicationId,
    ) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError> {
        let records = self.lock()?;
        let mut result: Vec<_> = records
            .values()
            .filter(|record| &record.application_id == application_id)
            .cloned()
            .collect();
        result.sort_by_key(|record| (record.created_unix_seconds, record.id.as_u128()));
        Ok(result)
    }

    fn find_for_application(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
    ) -> Result<Option<PermissionGrantRecord>, GrantRepositoryError> {
        Ok(self
            .lock()?
            .get(&grant_id.as_u128())
            .filter(|record| &record.application_id == application_id)
            .cloned())
    }

    fn store(
        &self,
        record: PermissionGrantRecord,
        issuing_session_id: &str,
    ) -> Result<(), GrantRepositoryError> {
        if !record.has_valid_metadata()
            || record.revoked_unix_seconds.is_some()
            || issuing_session_id.is_empty()
            || issuing_session_id.len() > 128
            || issuing_session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }

        // Lock the session barrier before the record map. Session teardown
        // takes the same lock order, making admission and closure atomic.
        let ended_sessions = self.ended_sessions.lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        if ended_sessions.contains(issuing_session_id) {
            return Err(GrantRepositoryError::TransactionFailed);
        }
        let mut records = self.lock()?;
        let id = record.id.as_u128();
        if records.contains_key(&id) {
            return Err(GrantRepositoryError::TransactionFailed);
        }
        records.insert(id, record);
        Ok(())
    }

    fn revoke(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
        revoked_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError> {
        let mut records = self.lock()?;
        let Some(record) = records.get_mut(&grant_id.as_u128()) else {
            return Ok(false);
        };
        if &record.application_id != application_id {
            return Ok(false);
        }
        if record.revoked_unix_seconds.is_some() {
            return Ok(false);
        }
        if revoked_unix_seconds < record.created_unix_seconds {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        record.revoked_unix_seconds = Some(revoked_unix_seconds);
        Ok(true)
    }

    fn remove_session_grants(
        &self,
        application_id: &ApplicationId,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let mut records = self.lock()?;
        let before = records.len();
        records.retain(|_, record| {
            &record.application_id != application_id
                || record.scope != super::PermissionScope::Session
                || record.session_id.as_deref() != Some(session_id)
        });
        Ok((before - records.len()) as u64)
    }

    fn remove_all_session_grants(
        &self,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        // Mark the session ended while holding the same admission barrier
        // used by store(); no later session grant can pass this point.
        let mut ended_sessions = self.ended_sessions.lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        ended_sessions.insert(session_id.to_owned());
        let mut records = self.lock()?;
        let before = records.len();
        records.retain(|_, record| {
            record.scope != super::PermissionScope::Session
                || record.session_id.as_deref() != Some(session_id)
        });
        Ok((before - records.len()) as u64)
    }

    fn is_session_active(&self, session_id: &str) -> Result<bool, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let ended_sessions = self.ended_sessions.lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        Ok(!ended_sessions.contains(session_id))
    }

    fn has_active_grant(
        &self,
        application_id: &ApplicationId,
        capability: ApplicationCapability,
        session_id: Option<&str>,
        now_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError> {
        let records = self.lock()?;
        Ok(records.values().any(|record| {
            &record.application_id == application_id
                && record.capability == capability
                && record.has_valid_metadata()
                && record.is_within_time_window(now_unix_seconds)
                && match record.scope {
                    super::PermissionScope::Persistent => true,
                    super::PermissionScope::Session => record.session_id.as_deref() == session_id,
                }
        }))
    }
}

/// Failures from the broker's grant storage adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantRepositoryError {
    Unavailable,
    CorruptRecord,
    TransactionFailed,
    PermissionDenied,
}
