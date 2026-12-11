// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — security key contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opaque key identity and lifecycle contracts.
//!
//! Key material is deliberately absent. Implementations keep secret bytes
//! inside the trusted key provider and expose only opaque handles.

/// Stable purpose label used for key separation and policy enforcement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum KeyPurpose {
    ApplicationData = 1,
    ClipboardHistory = 2,
    CredentialVault = 3,
    ServiceIdentity = 4,
    SecurityAudit = 5,
}

/// Ownership boundary for a key. Values are identifiers, never credentials.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyScope {
    UserProfile(String),
    SystemService(String),
}

impl KeyScope {
    pub fn validate(&self) -> Result<(), KeyManagementError> {
        let value = match self {
            Self::UserProfile(value) | Self::SystemService(value) => value,
        };
        if value.trim().is_empty()
            || value.len() > super::MAX_ENCRYPTION_CONTEXT_FIELD_BYTES
            || value.chars().any(char::is_control)
        {
            return Err(KeyManagementError::InvalidScope);
        }
        Ok(())
    }
}

/// Opaque provider-issued reference. It is not key material and is not
/// sufficient to authorize use: the provider must verify purpose, scope,
/// caller identity and current policy on every operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyHandle(u128);

impl KeyHandle {
    /// Constructs a handle returned by a trusted key provider.
    ///
    /// The value must be an unpredictable provider-side identifier, not
    /// derived from secret bytes and never accepted as proof of authorization.
    pub fn from_provider(value: u128) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u128 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    Active,
    RotationPending,
    Retired,
    Revoked,
}

/// Non-secret metadata for one managed key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDescriptor {
    pub handle: KeyHandle,
    pub scope: KeyScope,
    pub purpose: KeyPurpose,
    pub version: u32,
    pub state: KeyState,
}

/// Trusted key lifecycle boundary. Implementations must not return raw key
/// bytes, must enforce caller/service identity and must fail closed if the
/// platform key source or policy is unavailable.
pub trait KeyStore: Send + Sync {
    fn create_key(
        &self,
        scope: &KeyScope,
        purpose: KeyPurpose,
    ) -> Result<KeyDescriptor, KeyManagementError>;

    fn active_key(
        &self,
        scope: &KeyScope,
        purpose: KeyPurpose,
    ) -> Result<KeyDescriptor, KeyManagementError>;

    fn retire_key(&self, handle: KeyHandle) -> Result<(), KeyManagementError>;

    fn revoke_key(&self, handle: KeyHandle) -> Result<(), KeyManagementError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyManagementError {
    InvalidScope,
    ProviderUnavailable,
    KeyNotFound,
    KeyRevoked,
    KeyRetired,
    PolicyDenied,
    HardwareUnavailable,
    RecoveryRequired,
    RotationRequired,
}
