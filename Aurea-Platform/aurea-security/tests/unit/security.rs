// SPDX-License-Identifier: GPL-3.0-or-later
// Security crate tests migrated from src/tests.rs.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — cryptographic adapter tests
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use aurea_desktop_api::security::{
    AeadProvider, CryptoError, EncryptedPayload, EncryptionContext, KeyHandle, KeyPurpose, KeyScope,
};
use zeroize::Zeroizing;

use crate::{KeyMaterialProvider, XChaCha20Poly1305Provider};

const TEST_KEY_HANDLE: u128 = 7;

struct TestKeyProvider {
    key: Arc<Zeroizing<[u8; 32]>>,
}

impl TestKeyProvider {
    fn new() -> Self {
        Self {
            key: Arc::new(Zeroizing::new([0x42; 32])),
        }
    }
}

impl KeyMaterialProvider for TestKeyProvider {
    fn with_key<T>(
        &self,
        handle: KeyHandle,
        context: &EncryptionContext,
        operation: impl FnOnce(&[u8; 32]) -> Result<T, CryptoError>,
    ) -> Result<T, CryptoError> {
        if handle.value() != TEST_KEY_HANDLE {
            return Err(CryptoError::KeyUnavailable);
        }
        if context.purpose() != KeyPurpose::ApplicationData {
            return Err(CryptoError::KeyPurposeMismatch);
        }
        if context.scope() != &KeyScope::UserProfile("profile-test".to_owned()) {
            return Err(CryptoError::KeyScopeMismatch);
        }
        operation(&self.key)
    }
}

fn context() -> EncryptionContext {
    EncryptionContext::new(
        "it.aureaos.security-test",
        KeyScope::UserProfile("profile-test".to_owned()),
        b"encrypted-record-test".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid test context")
}

fn provider() -> XChaCha20Poly1305Provider<TestKeyProvider> {
    XChaCha20Poly1305Provider::new(TestKeyProvider::new())
}

fn key_handle() -> KeyHandle {
    KeyHandle::from_provider(TEST_KEY_HANDLE)
}

#[test]
fn round_trip_preserves_plaintext() {
    let provider = provider();
    let plaintext = b"AureaOS authenticated clipboard history";
    let encrypted = provider
        .seal(key_handle(), &context(), plaintext)
        .expect("encryption succeeds");

    assert_ne!(encrypted.ciphertext, plaintext);
    assert_eq!(
        provider
            .open(key_handle(), &context(), &encrypted)
            .expect("authentication and decryption succeed"),
        plaintext
    );
}

#[test]
fn each_encryption_uses_a_fresh_random_nonce() {
    let provider = provider();
    let first = provider
        .seal(key_handle(), &context(), b"same input")
        .expect("first encryption succeeds");
    let second = provider
        .seal(key_handle(), &context(), b"same input")
        .expect("second encryption succeeds");

    assert_ne!(first.nonce, second.nonce);
    assert_ne!(first.ciphertext, second.ciphertext);
}

#[test]
fn modified_ciphertext_is_rejected_without_plaintext() {
    let provider = provider();
    let mut encrypted = provider
        .seal(key_handle(), &context(), b"secret")
        .expect("encryption succeeds");
    encrypted.ciphertext[0] ^= 0x80;

    assert_eq!(
        provider.open(key_handle(), &context(), &encrypted),
        Err(CryptoError::AuthenticationFailed)
    );
}

#[test]
fn modified_nonce_is_rejected() {
    let provider = provider();
    let mut encrypted = provider
        .seal(key_handle(), &context(), b"secret")
        .expect("encryption succeeds");
    encrypted.nonce[0] ^= 0x01;

    assert_eq!(
        provider.open(key_handle(), &context(), &encrypted),
        Err(CryptoError::AuthenticationFailed)
    );
}

#[test]
fn different_record_context_cannot_decrypt_ciphertext() {
    let provider = provider();
    let encrypted = provider
        .seal(key_handle(), &context(), b"secret")
        .expect("encryption succeeds");
    let other_context = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-test".to_owned()),
        b"another-record".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid alternate context");

    assert_eq!(
        provider.open(key_handle(), &other_context, &encrypted),
        Err(CryptoError::AuthenticationFailed)
    );
}

#[test]
fn invalid_key_scope_is_rejected_by_key_provider() {
    let provider = provider();
    let encrypted = provider
        .seal(key_handle(), &context(), b"secret")
        .expect("encryption succeeds");
    let wrong_scope = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("other-profile".to_owned()),
        b"history-entry-test".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid alternate scope");

    assert_eq!(
        provider.open(key_handle(), &wrong_scope, &encrypted),
        Err(CryptoError::KeyScopeMismatch)
    );
}

#[test]
fn malformed_envelopes_are_rejected_before_decryption() {
    let provider = provider();
    let malformed = EncryptedPayload::from_provider(
        1,
        aurea_desktop_api::security::EncryptionAlgorithm::XChaCha20Poly1305,
        [0; 24],
        Vec::new(),
    );

    assert_eq!(malformed, Err(CryptoError::InvalidEnvelope));
    let mut valid = provider
        .seal(key_handle(), &context(), b"secret")
        .expect("encryption succeeds");
    valid.format_version = 2;

    assert_eq!(
        provider.open(key_handle(), &context(), &valid),
        Err(CryptoError::UnsupportedVersion)
    );
}

#[test]
fn unknown_key_handle_fails_closed() {
    let provider = provider();
    assert_eq!(
        provider.seal(KeyHandle::from_provider(99), &context(), b"secret"),
        Err(CryptoError::KeyUnavailable)
    );
}
