// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — internal security service contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent security contracts for AureaOS.
//!
//! The module contains both trusted service-to-service contracts and narrowly
//! scoped application integration interfaces. Application-facing operations
//! never expose raw keys, engine commands, filesystem paths or policy budgets.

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
    ShieldSettingsCommandError, ShieldSettingsController, ShieldSettingsReceiver,
    shield_settings_channel,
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
#[path = "../../tests/unit/security_contract.rs"]
mod tests;
