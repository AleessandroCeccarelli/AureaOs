// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — permission broker contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed permission requests and broker boundaries.
//!
//! These contracts deliberately separate an application's declared
//! capabilities from grants issued by the desktop. They do not implement
//! authentication, persistence, consent UI or operation-time enforcement.

use super::{ApplicationCapability, ApplicationId, PermissionScope};

/// Maximum length of a user-facing permission purpose.
pub const MAX_PERMISSION_PURPOSE_BYTES: usize = 512;

/// Opaque identifier assigned by the trusted broker to a grant.
///
/// Construction through the Rust API is restricted to this crate. The value
/// is only a broker-side lookup key, never a bearer token or proof of
/// authorization; the broker must verify ownership and current grant state
/// on every operation. Deserialization does not confer any authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct PermissionGrantId(u128);

impl PermissionGrantId {
    pub(crate) const fn from_broker(value: u128) -> Self {
        Self(value)
    }

    pub const fn as_u128(self) -> u128 {
        self.0
    }

    /// Parses the canonical decimal wire representation of an opaque grant ID.
    /// This identifier is never an authorization credential; broker operations
    /// must still authenticate the caller and enforce grant ownership.
    pub fn from_wire_decimal(value: &str) -> Option<Self> {
        if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
            return None;
        }
        if !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        value
            .parse::<u128>()
            .ok()
            .filter(|parsed| *parsed != 0)
            .map(Self)
    }
}

/// Authenticated application context resolved by the trusted transport layer.
///
/// There is intentionally no public constructor and no deserialization
/// implementation. A future D-Bus adapter must derive the peer from the
/// incoming message, resolve its OS identity and map it to installed
/// application metadata before creating this context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedApplication {
    application_id: ApplicationId,
    session_id: String,
    declared_capabilities: Vec<ApplicationCapability>,
}

impl AuthenticatedApplication {
    pub(crate) fn from_verified_transport(
        application_id: ApplicationId,
        session_id: String,
        declared_capabilities: Vec<ApplicationCapability>,
    ) -> Self {
        Self {
            application_id,
            session_id,
            declared_capabilities,
        }
    }

    pub fn application_id(&self) -> &ApplicationId {
        &self.application_id
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Capabilities declared by the trusted installed application manifest.
    pub fn declares(&self, capability: ApplicationCapability) -> bool {
        self.declared_capabilities.contains(&capability)
    }
}

/// An application's request for one system capability.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CapabilityRequest {
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
    /// Untrusted, application-supplied explanation shown in the system consent interface.
    ///
    /// This string is not a manifest declaration, proof of intent or system-verified
    /// statement. Trusted consent surfaces must label it as text supplied by the
    /// requesting application and keep the authenticated application identity distinct.
    pub purpose: String,
}

impl CapabilityRequest {
    pub fn validate(&self) -> Result<(), CapabilityRequestError> {
        let purpose = self.purpose.trim();
        if purpose.is_empty() {
            return Err(CapabilityRequestError::MissingPurpose);
        }
        if purpose.len() > MAX_PERMISSION_PURPOSE_BYTES {
            return Err(CapabilityRequestError::PurposeTooLong);
        }
        if purpose.chars().any(char::is_control) {
            return Err(CapabilityRequestError::InvalidPurpose);
        }
        Ok(())
    }
}

/// Result of evaluating a permission request.
///
/// A request requiring consent is not a grant. The application must wait for
/// an explicit decision from the trusted desktop broker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionDecision {
    Granted,
    Denied,
    RequiresUserConsent,
}

/// A broker-issued grant record. Presence in a client-side cache is never
/// sufficient to authorize a system operation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PermissionGrantRecord {
    pub id: PermissionGrantId,
    pub application_id: ApplicationId,
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
    /// Present only for session-scoped grants; invalidated when that session ends.
    #[serde(default)]
    pub session_id: Option<String>,
    pub created_unix_seconds: u64,
    #[serde(default)]
    pub expires_unix_seconds: Option<u64>,
    #[serde(default)]
    pub revoked_unix_seconds: Option<u64>,
}

impl PermissionGrantRecord {
    /// Checks structural consistency between scope and session binding.
    pub fn has_valid_scope_binding(&self) -> bool {
        match self.scope {
            PermissionScope::Session => self.session_id.as_ref().is_some_and(|id| !id.is_empty()),
            PermissionScope::Persistent => self.session_id.is_none(),
        }
    }

    /// Checks every invariant required before a grant record can be stored
    /// or trusted after deserialization.
    pub fn has_valid_metadata(&self) -> bool {
        self.id.as_u128() != 0
            && self.has_valid_scope_binding()
            && self
                .expires_unix_seconds
                .is_none_or(|expires| expires > self.created_unix_seconds)
            && self
                .revoked_unix_seconds
                .is_none_or(|revoked| revoked >= self.created_unix_seconds)
    }

    /// Returns whether the record's time bounds permit use at the supplied
    /// timestamp. The broker must still check revocation and policy state.
    pub fn is_within_time_window(&self, now_unix_seconds: u64) -> bool {
        self.created_unix_seconds <= now_unix_seconds
            && self
                .expires_unix_seconds
                .is_none_or(|expires| now_unix_seconds < expires)
            && self.revoked_unix_seconds.is_none()
    }
}

/// Storage- and transport-independent permission broker boundary.
///
/// Implementations must obtain `AuthenticatedApplication` only from a
/// verified transport identity resolver. They must fail closed when identity
/// resolution or policy evaluation fails, and re-check grants for every
/// protected operation rather than trusting an earlier client response.
pub trait PermissionBroker: Send + Sync {
    fn request_capability(
        &self,
        caller: &AuthenticatedApplication,
        request: CapabilityRequest,
    ) -> Result<PermissionDecision, PermissionBrokerError>;

    /// Checks current authorization for a protected operation.
    ///
    /// Implementations must re-check current policy and authoritative grant
    /// storage on every call; a previous successful decision is not reusable
    /// as proof of authorization.
    fn has_active_grant(
        &self,
        caller: &AuthenticatedApplication,
        capability: ApplicationCapability,
    ) -> Result<bool, PermissionBrokerError>;

    fn list_grants(
        &self,
        caller: &AuthenticatedApplication,
    ) -> Result<Vec<PermissionGrantRecord>, PermissionBrokerError>;

    fn revoke_grant(
        &self,
        caller: &AuthenticatedApplication,
        grant_id: PermissionGrantId,
    ) -> Result<(), PermissionBrokerError>;

    /// Removes this application's session-scoped grants for the caller's
    /// authenticated session. This does not terminate the login session,
    /// close session-wide grant admission or affect other applications.
    /// Persistent grants must remain untouched. Only the trusted
    /// PermissionBrokerAdministration surface may end the whole login session.
    fn end_session(&self, caller: &AuthenticatedApplication) -> Result<u64, PermissionBrokerError>;
}

/// Validation failures for application permission requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityRequestError {
    MissingPurpose,
    PurposeTooLong,
    InvalidPurpose,
}

/// Errors returned by a permission broker implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionBrokerError {
    InvalidRequest,
    IdentityUnavailable,
    PolicyUnavailable,
    StorageUnavailable,
    GrantNotFound,
    PermissionDenied,
}

impl From<CapabilityRequestError> for PermissionBrokerError {
    fn from(_: CapabilityRequestError) -> Self {
        Self::InvalidRequest
    }
}

/// Privileged administration surface for trusted system settings only.
/// Never expose this trait through an application IPC context.
pub trait PermissionBrokerAdministration: Send + Sync {
    fn list_all_grants(&self) -> Result<Vec<PermissionGrantRecord>, PermissionBrokerError>;

    /// Removes every session-scoped grant bound to an ended logind session.
    /// This privileged operation must remain inside trusted Shell composition
    /// and must never be exposed on the application-facing D-Bus interface.
    fn end_session(&self, session_id: &str) -> Result<u64, PermissionBrokerError>;

    fn revoke_application_grant(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
        expected_capability: ApplicationCapability,
    ) -> Result<(), PermissionBrokerError>;
}
