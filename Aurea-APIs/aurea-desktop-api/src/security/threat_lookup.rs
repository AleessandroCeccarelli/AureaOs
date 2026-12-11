// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — threat intelligence lookup contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed, fail-closed lookup results for local threat-intelligence providers.
//!
//! The initial contract covers exact SHA-256 file indicators only. A no-match
//! means only that this generation contains no matching supported indicator;
//! it is never a statement that the file is safe.

use super::{ThreatIntelGeneration, ThreatIntelSourceId};

/// Maximum UTF-8 byte length of a threat-intelligence indicator identifier.
pub const MAX_THREAT_INTEL_INDICATOR_ID_BYTES: usize = 128;

/// Exact SHA-256 digest of a file's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThreatIntelFileHashSha256([u8; 32]);

impl ThreatIntelFileHashSha256 {
    pub const fn new(digest: [u8; 32]) -> Self {
        Self(digest)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Bounded identifier for the matching indicator within its source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ThreatIntelIndicatorId(String);

impl ThreatIntelIndicatorId {
    pub fn new(value: impl Into<String>) -> Result<Self, ThreatIntelLookupError> {
        let value = value.into();
        let bytes = value.as_bytes();
        let valid = !bytes.is_empty()
            && bytes.len() <= MAX_THREAT_INTEL_INDICATOR_ID_BYTES
            && bytes[0].is_ascii_alphanumeric()
            && bytes.iter().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b':')
            });

        if !valid {
            return Err(ThreatIntelLookupError::InvalidIndicatorId);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Provenance attached to a positive indicator match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatIntelMatch {
    source: ThreatIntelSourceId,
    indicator_id: ThreatIntelIndicatorId,
}

impl ThreatIntelMatch {
    pub const fn new(
        source: ThreatIntelSourceId,
        indicator_id: ThreatIntelIndicatorId,
    ) -> Self {
        Self {
            source,
            indicator_id,
        }
    }

    pub fn source(&self) -> &ThreatIntelSourceId {
        &self.source
    }

    pub fn indicator_id(&self) -> &ThreatIntelIndicatorId {
        &self.indicator_id
    }
}

/// Result of querying one verified intelligence generation.
///
/// NoMatch is deliberately distinct from Unavailable and Stale. Consumers
/// must not convert any of these states into a clean bill of health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreatIntelLookupResult {
    Match {
        generation: ThreatIntelGeneration,
        indicator: ThreatIntelMatch,
    },
    NoMatch {
        generation: ThreatIntelGeneration,
    },
    Stale {
        generation: ThreatIntelGeneration,
    },
    Unavailable,
}

/// Local exact-hash lookup boundary.
///
/// Implementations must only report Match/NoMatch for an authenticated,
/// integrity-checked generation. If that cannot be established, return
/// Stale or Unavailable. This contract does not authorize blocking,
/// quarantine, process termination or other response actions.
pub trait ThreatIntelLookup: Send + Sync {
    fn lookup_sha256(
        &self,
        file_hash: ThreatIntelFileHashSha256,
    ) -> ThreatIntelLookupResult;
}

/// Validation errors for lookup identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatIntelLookupError {
    InvalidIndicatorId,
}
