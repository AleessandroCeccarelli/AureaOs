// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — XChaCha20-Poly1305 adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated encryption implementation backed by RustCrypto.
//!
//! Key material is borrowed only for the duration of a provider callback.
//! This adapter never creates, persists, derives, or exports master keys.

use aurea_desktop_api::security::{
    AeadProvider, CryptoError, EncryptedPayload, EncryptionAlgorithm, EncryptionContext, KeyHandle,
    MAX_ENCRYPTED_PAYLOAD_BYTES,
};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};

const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 24;
const AUTH_TAG_BYTES: usize = 16;

/// Trusted key-material boundary used only between AureaOS security adapters.
///
/// Implementations must authenticate the calling service, verify the key
/// handle's current state, purpose and scope against context, and keep key
/// bytes in provider-owned protected memory. The callback must not retain or
/// copy the borrowed key. Implementations should zeroize their backing secret
/// storage when its lifecycle ends.
pub trait KeyMaterialProvider: Send + Sync {
    fn with_key<T>(
        &self,
        handle: KeyHandle,
        context: &EncryptionContext,
        operation: impl FnOnce(&[u8; KEY_BYTES]) -> Result<T, CryptoError>,
    ) -> Result<T, CryptoError>;
}

/// XChaCha20-Poly1305 implementation of the shared AEAD contract.
pub struct XChaCha20Poly1305Provider<K> {
    keys: K,
}

impl<K> XChaCha20Poly1305Provider<K> {
    pub fn new(keys: K) -> Self {
        Self { keys }
    }
}

impl<K: KeyMaterialProvider> AeadProvider for XChaCha20Poly1305Provider<K> {
    fn seal(
        &self,
        key: KeyHandle,
        context: &EncryptionContext,
        plaintext: &[u8],
    ) -> Result<EncryptedPayload, CryptoError> {
        if plaintext.len() > MAX_ENCRYPTED_PAYLOAD_BYTES - AUTH_TAG_BYTES {
            return Err(CryptoError::PayloadTooLarge);
        }

        let mut nonce = [0_u8; NONCE_BYTES];
        getrandom::fill(&mut nonce).map_err(|_| CryptoError::RandomnessUnavailable)?;
        let aad = context.associated_data();

        let nonce_value =
            XNonce::try_from(nonce.as_slice()).map_err(|_| CryptoError::ProviderUnavailable)?;
        let ciphertext = self.keys.with_key(key, context, |key_bytes| {
            let cipher = XChaCha20Poly1305::new_from_slice(key_bytes)
                .map_err(|_| CryptoError::KeyUnavailable)?;
            cipher
                .encrypt(
                    &nonce_value,
                    Payload {
                        msg: plaintext,
                        aad: &aad,
                    },
                )
                .map_err(|_| CryptoError::ProviderUnavailable)
        })?;

        EncryptedPayload::from_provider(
            1,
            EncryptionAlgorithm::XChaCha20Poly1305,
            nonce,
            ciphertext,
        )
    }

    fn open(
        &self,
        key: KeyHandle,
        context: &EncryptionContext,
        payload: &EncryptedPayload,
    ) -> Result<Vec<u8>, CryptoError> {
        if payload.format_version != 1 {
            return Err(CryptoError::UnsupportedVersion);
        }
        if payload.algorithm != EncryptionAlgorithm::XChaCha20Poly1305 {
            return Err(CryptoError::UnsupportedAlgorithm);
        }
        if payload.ciphertext.len() < AUTH_TAG_BYTES
            || payload.ciphertext.len() > MAX_ENCRYPTED_PAYLOAD_BYTES
        {
            return Err(CryptoError::InvalidEnvelope);
        }

        let aad = context.associated_data();
        let nonce_value =
            XNonce::try_from(payload.nonce.as_slice()).map_err(|_| CryptoError::InvalidEnvelope)?;
        self.keys.with_key(key, context, |key_bytes| {
            let cipher = XChaCha20Poly1305::new_from_slice(key_bytes)
                .map_err(|_| CryptoError::KeyUnavailable)?;
            cipher
                .decrypt(
                    &nonce_value,
                    Payload {
                        msg: payload.ciphertext.as_slice(),
                        aad: &aad,
                    },
                )
                .map_err(|_| CryptoError::AuthenticationFailed)
        })
    }
}
