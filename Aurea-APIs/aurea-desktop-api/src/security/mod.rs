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
mod scan_service;
mod shield;
mod threat_generation;
mod threat_intelligence;
mod threat_lookup;

pub use crypto::{
    AeadProvider, CryptoError, EncryptedPayload, EncryptionAlgorithm, EncryptionContext,
    MAX_ENCRYPTED_PAYLOAD_BYTES, MAX_ENCRYPTION_CONTEXT_FIELD_BYTES,
};
pub use key::{
    KeyDescriptor, KeyHandle, KeyManagementError, KeyPurpose, KeyScope, KeyState, KeyStore,
};
pub use scan::{
    MAX_SCAN_SIGNATURE_ID_BYTES, ScanBudgetError, ScanContractError, ScanIncompleteReason,
    ScanObjectHandle, ScanRequest, ScanRequestId, ScanResourceBudget, ScanResult, ScanSignatureId,
    ScanTrigger, ScanVerdict, ScanWorkClass,
};
pub use scan_service::{ShieldScanOutcome, ShieldScanService};
pub use shield::{
    DetectionConfidence, EvidenceReference, IncidentId, IncidentLifecycleState,
    MAX_SECURITY_EVENT_EVIDENCE, ResponsePlan, ResponseScope, ResponseStrategy, SecurityEvent,
    SecurityEventError, SecurityEventKind, SecurityEventSource, SecuritySeverity, SecuritySubject,
    ShieldProtectionDegradation, ShieldProtectionProfile, ShieldProtectionSettings,
    ShieldProtectionState, SubjectIdentity, plan_response,
};
pub use threat_generation::{
    THREAT_INTEL_RETAINED_GENERATIONS_PER_SOURCE, ThreatIntelGenerationError,
    ThreatIntelGenerationFreshness, ThreatIntelGenerationSet, ThreatIntelGenerationState,
};
pub use threat_intelligence::{
    MAX_THREAT_INTEL_SOURCE_ID_BYTES, ThreatIntelGeneration, ThreatIntelMetadataError,
    ThreatIntelSourceId,
};
pub use threat_lookup::{
    MAX_THREAT_INTEL_INDICATOR_ID_BYTES, ThreatIntelFileHashSha256, ThreatIntelIndicatorId,
    ThreatIntelLookup, ThreatIntelLookupError, ThreatIntelLookupResult, ThreatIntelMatch,
};

#[cfg(test)]
mod tests;
