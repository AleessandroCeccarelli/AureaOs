// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated encryption contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated-encryption boundary for trusted AureaOS services.
//!
//! The implementation owns nonce generation and cryptographic operations.
//! Callers supply a scoped key handle and structured context, never raw keys.

use super::{KeyHandle, KeyPurpose, KeyScope};

/// Maximum plaintext/ciphertext accepted by this service contract (64 MiB).
pub const MAX_ENCRYPTED_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;
/// Maximum UTF-8 byte length of each textual context identifier.
pub const MAX_ENCRYPTION_CONTEXT_FIELD_BYTES: usize = 256;

/// Algorithm identifier stored in the authenticated envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncryptionAlgorithm {
    XChaCha20Poly1305,
}

/// Canonical record context authenticated as AEAD associated data.
///
/// The context binds ciphertext to its owning service, user/service scope,
/// record identity, purpose and schema version. It is not secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionContext {
    service_id: String,
    scope: KeyScope,
    record_id: Vec<u8>,
    purpose: KeyPurpose,
    schema_version: u32,
}

impl EncryptionContext {
    pub fn new(
        service_id: impl Into<String>,
        scope: KeyScope,
        record_id: impl Into<Vec<u8>>,
        purpose: KeyPurpose,
        schema_version: u32,
    ) -> Result<Self, CryptoError> {
        let service_id = service_id.into();
        let record_id = record_id.into();
        scope.validate().map_err(|_| CryptoError::InvalidContext)?;

        let scope_value = match &scope {
            KeyScope::UserProfile(value) | KeyScope::SystemService(value) => value,
        };
        if service_id.trim().is_empty()
            || service_id.len() > MAX_ENCRYPTION_CONTEXT_FIELD_BYTES
            || service_id.chars().any(char::is_control)
            || record_id.is_empty()
            || record_id.len() > MAX_ENCRYPTION_CONTEXT_FIELD_BYTES
            || schema_version == 0
            || scope_value.is_empty()
        {
            return Err(CryptoError::InvalidContext);
        }

        Ok(Self {
            service_id,
            scope,
            record_id,
            purpose,
            schema_version,
        })
    }

    pub fn service_id(&self) -> &str {
        &self.service_id
    }

    pub fn scope(&self) -> &KeyScope {
        &self.scope
    }

    pub fn record_id(&self) -> &[u8] {
        &self.record_id
    }

    pub fn purpose(&self) -> KeyPurpose {
        self.purpose
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Encodes a deterministic, length-prefixed AAD representation.
    /// The encryption adapter must authenticate these exact bytes and must
    /// reject a key whose registered scope/purpose differs from this context.
    pub fn associated_data(&self) -> Vec<u8> {
        let mut output = Vec::with_capacity(
            self.service_id.len() + self.record_id.len() + 32,
        );
        output.extend_from_slice(b"AUREA-AEAD\0");
        output.extend_from_slice(&1_u16.to_be_bytes());
        push_field(&mut output, self.service_id.as_bytes());
        match &self.scope {
            KeyScope::UserProfile(value) => {
                output.push(1);
                push_field(&mut output, value.as_bytes());
            }
            KeyScope::SystemService(value) => {
                output.push(2);
                push_field(&mut output, value.as_bytes());
            }
        }
        push_field(&mut output, &self.record_id);
        output.push(self.purpose as u8);
        output.extend_from_slice(&self.schema_version.to_be_bytes());
        output
    }
}

fn push_field(output: &mut Vec<u8>, field: &[u8]) {
    output.extend_from_slice(&(field.len() as u32).to_be_bytes());
    output.extend_from_slice(field);
}

/// Versioned authenticated ciphertext envelope. The nonce is public metadata;
/// ciphertext includes the authentication tag. Plaintext is never stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedPayload {
    pub format_version: u16,
    pub algorithm: EncryptionAlgorithm,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

impl EncryptedPayload {
    /// Constructs an envelope produced by the trusted AEAD adapter.
    pub fn from_provider(
        format_version: u16,
        algorithm: EncryptionAlgorithm,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
    ) -> Result<Self, CryptoError> {
        if format_version != 1
            || ciphertext.len() > MAX_ENCRYPTED_PAYLOAD_BYTES
            || ciphertext.is_empty()
        {
            return Err(CryptoError::InvalidEnvelope);
        }
        Ok(Self {
            format_version,
            algorithm,
            nonce,
            ciphertext,
        })
    }
}

/// Trusted AEAD provider. Implementations must generate a fresh nonce using
/// the OS CSPRNG, authenticate context.associated_data(), enforce key scope
/// and purpose, and never return unauthenticated plaintext.
pub trait AeadProvider: Send + Sync {
    fn seal(
        &self,
        key: KeyHandle,
        context: &EncryptionContext,
        plaintext: &[u8],
    ) -> Result<EncryptedPayload, CryptoError>;

    fn open(
        &self,
        key: KeyHandle,
        context: &EncryptionContext,
        payload: &EncryptedPayload,
    ) -> Result<Vec<u8>, CryptoError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    InvalidContext,
    InvalidEnvelope,
    PayloadTooLarge,
    UnsupportedVersion,
    UnsupportedAlgorithm,
    KeyUnavailable,
    KeyPurposeMismatch,
    KeyScopeMismatch,
    AuthenticationFailed,
    RandomnessUnavailable,
    ProviderUnavailable,
}
