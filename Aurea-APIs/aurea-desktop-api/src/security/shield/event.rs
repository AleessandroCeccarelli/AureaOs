// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Normalized security events
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{DetectionConfidence, SecuritySeverity};

/// Maximum number of opaque evidence references carried by one event.
pub const MAX_SECURITY_EVENT_EVIDENCE: usize = 16;

/// Trusted subsystem category that produced an event.
///
/// This is a category, not proof of source authenticity. Platform adapters
/// must authenticate the producer before constructing a trusted event.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SecurityEventSource {
    LinuxAudit,
    FileIntegrity,
    ProcessMonitor,
    MalwareScanner,
    ApplicationBroker,
    ServiceHealth,
    PolicyEngine,
}

/// Normalized security condition. Payloads and arbitrary command strings are
/// intentionally excluded from this contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecurityEventKind {
    ExecutionRequested,
    ExecutionBlocked,
    MalwareDetected,
    ProtectedFileChanged,
    UnauthorizedPrivilegeTransition,
    UnauthorizedCapabilityUse,
    SuspiciousProcessRelationship,
    PersistenceChange,
    SecurityServiceDegraded,
    AuditPipelineDegraded,
    PolicyViolation,
    /// The optional Shield protection layer became active.
    ProtectionEnabled,
    /// The optional Shield protection layer became disabled.
    ProtectionDisabled,
    /// The ClamAV scanning daemon is unavailable.
    ScannerUnavailable,
    /// The ClamAV signature database is missing or cannot be read.
    ThreatDatabaseUnavailable,
    /// The ClamAV signature database exceeded the accepted freshness window.
    ThreatDatabaseStale,
    /// A previously degraded Shield service or dependency recovered.
    SecurityServiceRecovered,
}

/// Kernel-derived identity of the process associated with an event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SubjectIdentity {
    pid: u32,
    uid: u32,
    gid: u32,
    process_start_time: u64,
}

impl SubjectIdentity {
    /// Creates an identity using kernel-derived values.
    ///
    /// The process start time prevents PID reuse from being mistaken for the
    /// same process. Zero is rejected because it cannot identify a process.
    pub fn new(
        pid: u32,
        uid: u32,
        gid: u32,
        process_start_time: u64,
    ) -> Result<Self, SecurityEventError> {
        if pid == 0 || process_start_time == 0 {
            return Err(SecurityEventError::InvalidSubjectIdentity);
        }
        Ok(Self {
            pid,
            uid,
            gid,
            process_start_time,
        })
    }

    pub const fn pid(self) -> u32 {
        self.pid
    }
    pub const fn uid(self) -> u32 {
        self.uid
    }
    pub const fn gid(self) -> u32 {
        self.gid
    }
    pub const fn process_start_time(self) -> u64 {
        self.process_start_time
    }
}

/// Optional process identity associated with a security event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecuritySubject {
    Process(SubjectIdentity),
    SystemService,
    Unknown,
}

/// Opaque reference to evidence stored by a trusted evidence provider.
///
/// It is not a filesystem path, content digest, URL or bearer capability.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EvidenceReference([u8; 16]);

impl EvidenceReference {
    pub fn new(bytes: [u8; 16]) -> Result<Self, SecurityEventError> {
        if bytes.iter().all(|byte| *byte == 0) {
            return Err(SecurityEventError::ZeroEvidenceReference);
        }
        Ok(Self(bytes))
    }

    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// Bounded, normalized security event.
///
/// Timestamps are Unix milliseconds supplied by the trusted platform
/// adapter. Raw logs, paths, command lines and user data do not belong here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SecurityEvent {
    id: [u8; 16],
    occurred_at_unix_ms: u64,
    source: SecurityEventSource,
    kind: SecurityEventKind,
    subject: SecuritySubject,
    severity: SecuritySeverity,
    confidence: DetectionConfidence,
    evidence: Vec<EvidenceReference>,
}

impl SecurityEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: [u8; 16],
        occurred_at_unix_ms: u64,
        source: SecurityEventSource,
        kind: SecurityEventKind,
        subject: SecuritySubject,
        severity: SecuritySeverity,
        confidence: DetectionConfidence,
        evidence: Vec<EvidenceReference>,
    ) -> Result<Self, SecurityEventError> {
        if id.iter().all(|byte| *byte == 0) {
            return Err(SecurityEventError::ZeroEventId);
        }
        if occurred_at_unix_ms == 0 {
            return Err(SecurityEventError::InvalidTimestamp);
        }
        if evidence.len() > MAX_SECURITY_EVENT_EVIDENCE {
            return Err(SecurityEventError::TooManyEvidenceReferences);
        }
        Ok(Self {
            id,
            occurred_at_unix_ms,
            source,
            kind,
            subject,
            severity,
            confidence,
            evidence,
        })
    }

    pub const fn id(&self) -> &[u8; 16] {
        &self.id
    }
    pub const fn occurred_at_unix_ms(&self) -> u64 {
        self.occurred_at_unix_ms
    }
    pub const fn source(&self) -> SecurityEventSource {
        self.source
    }
    pub const fn kind(&self) -> SecurityEventKind {
        self.kind
    }
    pub const fn subject(&self) -> SecuritySubject {
        self.subject
    }
    pub const fn severity(&self) -> SecuritySeverity {
        self.severity
    }
    pub const fn confidence(&self) -> DetectionConfidence {
        self.confidence
    }
    pub fn evidence(&self) -> &[EvidenceReference] {
        &self.evidence
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecurityEventError {
    ZeroEventId,
    InvalidTimestamp,
    InvalidSubjectIdentity,
    ZeroEvidenceReference,
    TooManyEvidenceReferences,
}
