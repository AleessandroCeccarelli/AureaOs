// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — internal security service contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for trusted AureaOS security services.
//!
//! These are service-to-service contracts, not an application-facing API.
//! They carry opaque key handles and authenticated-encryption envelopes;
//! raw master keys must never cross this boundary.

mod crypto;
mod key;
mod scan;
mod threat_intelligence;
mod threat_lookup;

pub use crypto::{
    AeadProvider, CryptoError, EncryptedPayload, EncryptionAlgorithm, EncryptionContext,
    MAX_ENCRYPTED_PAYLOAD_BYTES, MAX_ENCRYPTION_CONTEXT_FIELD_BYTES,
};
pub use key::{
    KeyDescriptor, KeyHandle, KeyManagementError, KeyPurpose, KeyScope, KeyState, KeyStore,
};
pub use scan::{ScanBudgetError, ScanResourceBudget, ScanTrigger, ScanWorkClass};
pub use threat_intelligence::{
    MAX_THREAT_INTEL_SOURCE_ID_BYTES, ThreatIntelGeneration, ThreatIntelMetadataError,
    ThreatIntelSourceId,
};
pub use threat_lookup::{
    ThreatIntelFileHashSha256, ThreatIntelIndicatorId, ThreatIntelLookup,
    ThreatIntelLookupError, ThreatIntelLookupResult, ThreatIntelMatch,
    MAX_THREAT_INTEL_INDICATOR_ID_BYTES,
};

#[cfg(test)]
mod tests;
