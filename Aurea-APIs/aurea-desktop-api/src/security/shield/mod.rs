// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shield contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for system-wide security monitoring.
//!
//! These types describe evidence and proposed responses. They do not collect
//! telemetry, authorize callers, block operations or execute remediation.

mod commands;
mod confidence;
mod event;
mod incident;
mod protection;
mod preferences;
mod response;
mod severity;
mod status;

pub use commands::{ShieldSettingsCommandError, ShieldSettingsController, ShieldSettingsReceiver, shield_settings_channel};
pub use confidence::DetectionConfidence;
pub use event::{
    EvidenceReference, MAX_SECURITY_EVENT_EVIDENCE, SecurityEvent, SecurityEventError,
    SecurityEventKind, SecurityEventSource, SecuritySubject, SubjectIdentity,
};
pub use incident::{IncidentId, IncidentLifecycleState};
pub use protection::{ShieldProtectionProfile, ShieldProtectionSettings};
pub use preferences::{ShieldProtectionPreferencesController, ShieldProtectionPreferencesSnapshot};
pub use response::{ResponsePlan, ResponseScope, ResponseStrategy, plan_response};
pub use severity::SecuritySeverity;
pub use status::{
    ShieldProtectionDegradation, ShieldProtectionSnapshot, ShieldProtectionState,
    ShieldProtectionStatusController,
};
