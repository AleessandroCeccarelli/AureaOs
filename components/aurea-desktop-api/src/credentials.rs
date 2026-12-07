// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — mediated credential and passkey contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Passkey/WebAuthn request contracts for a system credential broker.
//!
//! The broker owns authenticator access and private key material. Applications
//! receive only the standards-defined authentication result needed to complete
//! the WebAuthn ceremony; they never receive private keys or raw authenticator
//! storage.

/// Maximum WebAuthn challenge size accepted by the desktop broker.
pub const MAX_WEBAUTHN_CHALLENGE_BYTES: usize = 1024;

/// Maximum relying-party identifier length.
pub const MAX_RELYING_PARTY_ID_BYTES: usize = 253;

/// User-verification requirement requested by the relying party.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UserVerification {
    Required,
    Preferred,
    Discouraged,
}

/// User-facing mediation behavior for a credential operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialMediation {
    Required,
    Conditional,
}

/// Opaque request identifier assigned by the credential broker.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CredentialRequestId(String);

impl CredentialRequestId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        (!value.trim().is_empty() && value.len() <= 128).then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A request to perform a WebAuthn assertion using a system-managed passkey.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PasskeyAssertionRequest {
    relying_party_id: String,
    challenge: Vec<u8>,
    user_verification: UserVerification,
    mediation: CredentialMediation,
}

impl PasskeyAssertionRequest {
    pub fn new(
        relying_party_id: impl Into<String>,
        challenge: Vec<u8>,
        user_verification: UserVerification,
        mediation: CredentialMediation,
    ) -> Option<Self> {
        let relying_party_id = relying_party_id.into();
        let valid_rp = !relying_party_id.is_empty()
            && relying_party_id.len() <= MAX_RELYING_PARTY_ID_BYTES
            && relying_party_id.is_ascii()
            && !relying_party_id.starts_with('.')
            && !relying_party_id.ends_with('.')
            && !relying_party_id.contains("..")
            && relying_party_id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-');
        if !valid_rp || challenge.is_empty() || challenge.len() > MAX_WEBAUTHN_CHALLENGE_BYTES {
            return None;
        }
        Some(Self {
            relying_party_id,
            challenge,
            user_verification,
            mediation,
        })
    }

    pub fn relying_party_id(&self) -> &str {
        &self.relying_party_id
    }

    pub fn challenge(&self) -> &[u8] {
        &self.challenge
    }

    pub const fn user_verification(&self) -> UserVerification {
        self.user_verification
    }

    pub const fn mediation(&self) -> CredentialMediation {
        self.mediation
    }
}

/// WebAuthn assertion result returned to the requesting application.
///
/// These fields are public protocol response bytes, not private key material.
/// The broker must bind the result to the authenticated caller and request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PasskeyAssertion {
    pub credential_id: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub client_data_json: Vec<u8>,
    pub signature: Vec<u8>,
    pub user_handle: Option<Vec<u8>>,
}

/// Result of a mediated passkey operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialResult {
    Assertion(PasskeyAssertion),
    Cancelled,
    NoCredential,
}

/// Credential broker service boundary.
///
/// Implementations must verify the caller's authenticated identity, origin/RP
/// relationship, request freshness and capability grant before invoking any
/// authenticator. No implementation may expose private keys.
pub trait CredentialProvider: Send + Sync {
    fn get_assertion(
        &self,
        request: PasskeyAssertionRequest,
    ) -> Result<CredentialResult, CredentialError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialError {
    Unavailable,
    AccessDenied,
    InvalidRequest,
    OriginNotAllowed,
    UserVerificationFailed,
    RateLimited,
    AuthenticatorFailure,
}
