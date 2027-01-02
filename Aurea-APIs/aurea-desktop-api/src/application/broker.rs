// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission broker orchestration
// Copyright (C) 2026 Alessandro Ceccarelli

//! Storage- and transport-independent permission broker orchestration.
//!
//! The broker coordinates policy, consent and grant persistence. It is not a
//! D-Bus service and must only be instantiated by a trusted system process
//! after the caller has been authenticated by the transport adapter.

use std::sync::Arc;

use crate::system_policy::AUREAOS_SYSTEM_POLICY;

use super::{
    ApplicationCapability, AuthenticatedApplication, CapabilityPolicy, CapabilityRequest,
    GrantRepository, GrantRepositoryError, PermissionBroker, PermissionBrokerAdministration,
    PermissionBrokerError, PermissionDecision, PermissionGrantId, PermissionGrantRecord,
    PermissionScope, PolicyEvaluationError, PolicyOutcome,
};

/// Trusted source of wall-clock timestamps used for grant metadata.
pub trait PermissionClock: Send + Sync {
    fn now_unix_seconds(&self) -> Result<u64, PermissionBrokerError>;
}

/// Source of unique broker-owned grant identifiers.
pub trait GrantIdGenerator: Send + Sync {
    fn next_id(&self) -> Result<u128, PermissionBrokerError>;
}

/// AureaOS-owned user-consent surface adapter.
///
/// The implementation must display the authenticated application identity,
/// requested capability, the application's explicitly untrusted purpose
/// statement and the requested lifetime. It must not present app-supplied
/// purpose text as system-verified, and must never infer approval from a
/// dismissed or unavailable dialog.
pub trait PermissionConsent: Send + Sync {
    fn request_consent(
        &self,
        caller: &AuthenticatedApplication,
        request: &CapabilityRequest,
    ) -> Result<ConsentDecision, PermissionBrokerError>;
}

/// Explicit outcome from the system consent interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentDecision {
    Approved,
    Denied,
    Cancelled,
}

/// Coordinates capability policy, user consent and durable grant storage.
pub struct PermissionBrokerService {
    policy: &'static CapabilityPolicy,
    repository: Arc<dyn GrantRepository>,
    clock: Arc<dyn PermissionClock>,
    ids: Arc<dyn GrantIdGenerator>,
    consent: Arc<dyn PermissionConsent>,
}

impl PermissionBrokerService {
    pub fn new(
        repository: Arc<dyn GrantRepository>,
        clock: Arc<dyn PermissionClock>,
        ids: Arc<dyn GrantIdGenerator>,
        consent: Arc<dyn PermissionConsent>,
    ) -> Self {
        Self {
            policy: AUREAOS_SYSTEM_POLICY.capability_policy(),
            repository,
            clock,
            ids,
            consent,
        }
    }

    fn issue_grant(
        &self,
        caller: &AuthenticatedApplication,
        request: &CapabilityRequest,
        now: u64,
    ) -> Result<(), PermissionBrokerError> {
        let session_id = match request.scope {
            PermissionScope::Session => Some(caller.session_id().to_owned()),
            PermissionScope::Persistent => None,
        };

        let record = PermissionGrantRecord {
            id: PermissionGrantId::from_broker(self.ids.next_id()?),
            application_id: caller.application_id().clone(),
            capability: request.capability,
            scope: request.scope,
            session_id,
            created_unix_seconds: now,
            expires_unix_seconds: None,
            revoked_unix_seconds: None,
        };

        if !record.has_valid_scope_binding() {
            return Err(PermissionBrokerError::InvalidRequest);
        }

        self.repository
            .store(record, caller.session_id())
            .map_err(map_repository_error)
    }
}

impl PermissionBroker for PermissionBrokerService {
    fn request_capability(
        &self,
        caller: &AuthenticatedApplication,
        request: CapabilityRequest,
    ) -> Result<PermissionDecision, PermissionBrokerError> {
        request.validate()?;
        if !self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)?
        {
            return Ok(PermissionDecision::Denied);
        }

        let outcome = self
            .policy
            .evaluate(caller, &request)
            .map_err(|error| match error {
                PolicyEvaluationError::InvalidRequest(_) => PermissionBrokerError::InvalidRequest,
                PolicyEvaluationError::MissingCapabilityRule(_) => {
                    PermissionBrokerError::PolicyUnavailable
                }
            })?;

        if outcome == PolicyOutcome::Denied {
            return Ok(PermissionDecision::Denied);
        }

        let session_id = match request.scope {
            PermissionScope::Session => Some(caller.session_id()),
            PermissionScope::Persistent => None,
        };

        // Existing valid grants are reused without repeatedly prompting.
        let now = self.clock.now_unix_seconds()?;
        if self
            .repository
            .has_active_grant(caller.application_id(), request.capability, session_id, now)
            .map_err(map_repository_error)?
        {
            // Recheck after the grant lookup: session teardown may have
            // committed its tombstone while the persistent grant was read.
            if !self.repository
                .is_session_active(caller.session_id())
                .map_err(map_repository_error)?
            {
                return Ok(PermissionDecision::Denied);
            }
            return Ok(PermissionDecision::Granted);
        }

        if outcome == PolicyOutcome::RequiresUserConsent {
            match self.consent.request_consent(caller, &request)? {
                ConsentDecision::Approved => {}
                ConsentDecision::Denied | ConsentDecision::Cancelled => {
                    return Ok(PermissionDecision::Denied);
                }
            }
        }

        // Consent can remain open for up to two minutes. Timestamp the grant
        // at issuance, not before the user has made that decision.
        let issued_at = self.clock.now_unix_seconds()?;
        self.issue_grant(caller, &request, issued_at)?;
        Ok(PermissionDecision::Granted)
    }

    fn has_active_grant(
        &self,
        caller: &AuthenticatedApplication,
        capability: super::ApplicationCapability,
    ) -> Result<bool, PermissionBrokerError> {
        if !self.policy.permits_existing_grant(caller, capability) {
            return Ok(false);
        }
        if !self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)?
        {
            return Ok(false);
        }

        let now = self.clock.now_unix_seconds()?;
        let active = self.repository
            .has_active_grant(
                caller.application_id(),
                capability,
                Some(caller.session_id()),
                now,
            )
            .map_err(map_repository_error)?;
        if !active {
            return Ok(false);
        }
        // Keep the session check adjacent to the authorization result so a
        // concurrent teardown cannot leave a stale positive result.
        self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)
    }

    fn list_grants(
        &self,
        caller: &AuthenticatedApplication,
    ) -> Result<Vec<PermissionGrantRecord>, PermissionBrokerError> {
        if !self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)?
        {
            return Err(PermissionBrokerError::IdentityUnavailable);
        }
        let grants = self
            .repository
            .list_for_application(caller.application_id())
            .map_err(map_repository_error)?;
        // Listing is read-only, but do not return a snapshot obtained across
        // a concurrent session teardown to a caller whose session is now closed.
        if !self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)?
        {
            return Err(PermissionBrokerError::IdentityUnavailable);
        }
        Ok(grants)
    }

    fn revoke_grant(
        &self,
        caller: &AuthenticatedApplication,
        grant_id: PermissionGrantId,
    ) -> Result<(), PermissionBrokerError> {
        if !self.repository
            .is_session_active(caller.session_id())
            .map_err(map_repository_error)?
        {
            return Err(PermissionBrokerError::IdentityUnavailable);
        }
        let now = self.clock.now_unix_seconds()?;
        let existing = self
            .repository
            .find_for_application(caller.application_id(), grant_id)
            .map_err(map_repository_error)?;

        let Some(existing) = existing else {
            return Err(PermissionBrokerError::GrantNotFound);
        };

        // Revocation is idempotent for a grant already owned by this caller.
        // Ownership was established by find_for_application above; returning
        // success here does not disclose another application's grant state.
        if existing.revoked_unix_seconds.is_some() {
            return Ok(());
        }

        let revoked = self
            .repository
            .revoke(caller.application_id(), grant_id, now)
            .map_err(map_repository_error)?;

        if revoked {
            return Ok(());
        }

        // Another trusted broker operation may have revoked the same grant
        // between the ownership lookup and the mutation. Reconcile that race
        // against authoritative storage before deciding the result.
        match self
            .repository
            .find_for_application(caller.application_id(), grant_id)
            .map_err(map_repository_error)?
        {
            Some(record) if record.revoked_unix_seconds.is_some() => Ok(()),
            Some(_) | None => Err(PermissionBrokerError::GrantNotFound),
        }
    }

    fn end_session(&self, caller: &AuthenticatedApplication) -> Result<u64, PermissionBrokerError> {
        self.repository
            .remove_session_grants(caller.application_id(), caller.session_id())
            .map_err(map_repository_error)
    }
}

fn map_repository_error(error: GrantRepositoryError) -> PermissionBrokerError {
    match error {
        GrantRepositoryError::Unavailable
        | GrantRepositoryError::CorruptRecord
        | GrantRepositoryError::TransactionFailed => PermissionBrokerError::StorageUnavailable,
        GrantRepositoryError::PermissionDenied => PermissionBrokerError::PermissionDenied,
    }
}

impl PermissionBrokerAdministration for PermissionBrokerService {
    fn list_all_grants(&self) -> Result<Vec<PermissionGrantRecord>, PermissionBrokerError> {
        self.repository.list_all().map_err(map_repository_error)
    }

    fn end_session(&self, session_id: &str) -> Result<u64, PermissionBrokerError> {
        self.repository
            .remove_all_session_grants(session_id)
            .map_err(map_repository_error)
    }

    fn revoke_application_grant(
        &self,
        application_id: &super::ApplicationId,
        grant_id: PermissionGrantId,
        expected_capability: ApplicationCapability,
    ) -> Result<(), PermissionBrokerError> {
        let record = self
            .repository
            .find_for_application(application_id, grant_id)
            .map_err(map_repository_error)?
            .ok_or(PermissionBrokerError::GrantNotFound)?;
        if record.capability != expected_capability {
            return Err(PermissionBrokerError::PermissionDenied);
        }
        // A matching grant that is already revoked is an idempotent success.
        if record.revoked_unix_seconds.is_some() {
            return Ok(());
        }
        let now = self.clock.now_unix_seconds()?;
        if self
            .repository
            .revoke(application_id, grant_id, now)
            .map_err(map_repository_error)?
        {
            return Ok(());
        }

        // Reconcile concurrent revocation through the same ownership-scoped
        // lookup used above. A missing or still-active record is not success.
        match self
            .repository
            .find_for_application(application_id, grant_id)
            .map_err(map_repository_error)?
        {
            Some(current)
                if current.capability == expected_capability
                    && current.revoked_unix_seconds.is_some() =>
            {
                Ok(())
            }
            Some(_) => Err(PermissionBrokerError::PermissionDenied),
            None => Err(PermissionBrokerError::GrantNotFound),
        }
    }
}
