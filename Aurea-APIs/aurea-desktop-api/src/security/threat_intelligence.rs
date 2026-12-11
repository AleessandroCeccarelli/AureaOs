// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — threat intelligence metadata contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, technology-independent metadata for verified intelligence feeds.
//!
//! These types do not verify signatures, parse feed bytes, persist records or
//! decide whether an indicator is malicious. Those responsibilities belong
//! to trusted update and store implementations.

/// Maximum UTF-8 byte length of a threat-intelligence source identifier.
pub const MAX_THREAT_INTEL_SOURCE_ID_BYTES: usize = 64;

/// Stable identifier for an allow-listed intelligence source.
///
/// The identifier is a local policy key, not a URL, display name, credential
/// or proof that a source is trusted.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ThreatIntelSourceId(String);

impl ThreatIntelSourceId {
    pub fn new(value: impl Into<String>) -> Result<Self, ThreatIntelMetadataError> {
        let value = value.into();
        let bytes = value.as_bytes();
        let valid = !bytes.is_empty()
            && bytes.len() <= MAX_THREAT_INTEL_SOURCE_ID_BYTES
            && bytes[0].is_ascii_alphanumeric()
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.'));

        if !valid {
            return Err(ThreatIntelMetadataError::InvalidSourceId);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Verified metadata describing one immutable source generation.
///
/// Construction validates internal consistency only. A trusted update
/// pipeline must authenticate the manifest and verify the digest before this
/// value can describe an active generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatIntelGeneration {
    source: ThreatIntelSourceId,
    version: u64,
    published_at_unix: u64,
    expires_at_unix: u64,
    content_digest_sha256: [u8; 32],
    entry_count: u64,
}

impl ThreatIntelGeneration {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: ThreatIntelSourceId,
        version: u64,
        published_at_unix: u64,
        expires_at_unix: u64,
        content_digest_sha256: [u8; 32],
        entry_count: u64,
    ) -> Result<Self, ThreatIntelMetadataError> {
        if version == 0 {
            return Err(ThreatIntelMetadataError::InvalidVersion);
        }
        if expires_at_unix <= published_at_unix {
            return Err(ThreatIntelMetadataError::InvalidValidityWindow);
        }

        Ok(Self {
            source,
            version,
            published_at_unix,
            expires_at_unix,
            content_digest_sha256,
            entry_count,
        })
    }

    pub fn source(&self) -> &ThreatIntelSourceId {
        &self.source
    }

    pub const fn version(&self) -> u64 {
        self.version
    }

    pub const fn published_at_unix(&self) -> u64 {
        self.published_at_unix
    }

    pub const fn expires_at_unix(&self) -> u64 {
        self.expires_at_unix
    }

    pub const fn content_digest_sha256(&self) -> &[u8; 32] {
        &self.content_digest_sha256
    }

    pub const fn entry_count(&self) -> u64 {
        self.entry_count
    }

    /// Returns whether the generation is within its declared validity window.
    /// The caller must supply a trusted, current Unix timestamp.
    pub const fn is_valid_at(&self, now_unix: u64) -> bool {
        now_unix >= self.published_at_unix && now_unix < self.expires_at_unix
    }
}

/// Validation failures for source and generation metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatIntelMetadataError {
    InvalidSourceId,
    InvalidVersion,
    InvalidValidityWindow,
}
