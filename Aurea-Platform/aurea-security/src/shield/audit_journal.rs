// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — durable Shield security-event journal
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, durable storage for normalized Shield security events.
//!
//! The journal stores only typed metadata and opaque evidence references. It
//! never stores paths, command lines, file contents, credentials or clipboard
//! data. A fixed-size ring bounds retention and overwrites the oldest slot.

use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use super::health::{ShieldDependency, ShieldDependencyHealth};
use aurea_desktop_api::security::{
    DetectionConfidence, EvidenceReference, ScanResult, ScanVerdict, SecurityEvent,
    SecurityEventError, SecurityEventKind, SecurityEventSource, SecuritySeverity, SecuritySubject,
    ShieldProtectionState, SubjectIdentity,
};
use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive, StorageBackend,
    StorageError, StorageLimits,
};
use getrandom::fill;

const ARCHIVE_ID: &str = "aurea-shield-audit";
const SCHEMA_VERSION: u32 = 1;
const FORMAT_VERSION: u8 = 1;
const RECORD_MAGIC: &[u8; 4] = b"AUSA";
const METADATA_MAGIC: &[u8; 4] = b"AUSM";
const METADATA_KEY: &[u8] = b"journal-metadata";
const EVENT_KEY_PREFIX: &[u8] = b"event-";
const MAX_RECORD_BYTES: u64 = 320;
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024;
const MAX_RETAINED_EVENTS: u64 = 1_024;
const METADATA_BYTES: usize = 13;
const FIXED_RECORD_BYTES: usize = 63;
const EVENT_KEY_BYTES: usize = 10;

/// Errors returned by the durable Shield audit journal.
#[derive(Debug)]
pub enum ShieldAuditJournalError {
    Storage(StorageError),
    InvalidMetadata,
    InvalidRecord,
    InvalidLimit,
    SequenceExhausted,
    WriteStateUncertain,
    RandomSourceUnavailable,
    ClockUnavailable,
    Event(SecurityEventError),
}

impl std::fmt::Display for ShieldAuditJournalError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "Shield audit storage failed: {error:?}"),
            Self::InvalidMetadata => formatter.write_str("Shield audit metadata is invalid"),
            Self::InvalidRecord => formatter.write_str("Shield audit event record is invalid"),
            Self::InvalidLimit => formatter.write_str("Shield audit read limit is invalid"),
            Self::SequenceExhausted => formatter.write_str("Shield audit sequence is exhausted"),
            Self::WriteStateUncertain => formatter
                .write_str("Shield audit journal is unavailable after an uncertain durable write"),
            Self::RandomSourceUnavailable => {
                formatter.write_str("Shield event ID generation failed")
            }
            Self::ClockUnavailable => formatter.write_str("System clock timestamp is unavailable"),
            Self::Event(error) => write!(formatter, "Shield audit event is invalid: {error:?}"),
        }
    }
}

impl std::error::Error for ShieldAuditJournalError {}

impl From<StorageError> for ShieldAuditJournalError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

struct JournalState {
    next_sequence: u64,
    write_state_uncertain: bool,
}

/// Durable, bounded ring journal backed by the shared Aurea Storage service.
pub struct ShieldAuditJournal {
    archive: Box<dyn StorageArchive>,
    state: Mutex<JournalState>,
}

impl ShieldAuditJournal {
    /// Opens the dedicated durable archive and validates its sequence metadata.
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, ShieldAuditJournalError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID)?;
        let config = ArchiveConfig {
            schema_version: SCHEMA_VERSION,
            durability: Durability::Durable,
            limits: StorageLimits {
                maximum_record_bytes: MAX_RECORD_BYTES,
                maximum_archive_bytes: MAX_ARCHIVE_BYTES,
                maximum_scan_records: MAX_RETAINED_EVENTS as u32 + 1,
            },
        };
        let archive = backend.open_archive(&archive_id, config)?;
        archive.verify_integrity()?;
        let metadata_key = RecordKey::new(METADATA_KEY.to_vec())?;
        let next_sequence = match archive.get(&metadata_key)? {
            Some(value) => decode_metadata(value.as_bytes())?,
            None => {
                // A missing sequence record is a valid first-run state only
                // when the event namespace is also empty. Otherwise reopening
                // at sequence 1 could overwrite orphaned audit evidence.
                let existing_events =
                    archive.scan_prefix(EVENT_KEY_PREFIX, MAX_RETAINED_EVENTS as u32 + 1)?;
                if !existing_events.is_empty() {
                    return Err(ShieldAuditJournalError::InvalidMetadata);
                }
                1
            }
        };

        Ok(Self {
            archive,
            state: Mutex::new(JournalState {
                next_sequence,
                write_state_uncertain: false,
            }),
        })
    }

    /// Appends one normalized event in a durable transaction.
    ///
    /// The oldest slot is overwritten after 1,024 retained events. If commit
    /// succeeds but the durability barrier fails, the journal becomes
    /// write-disabled until reopened so sequence numbers cannot be reused.
    pub fn append(&self, event: &SecurityEvent) -> Result<u64, ShieldAuditJournalError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.write_state_uncertain {
            return Err(ShieldAuditJournalError::WriteStateUncertain);
        }
        let sequence = state.next_sequence;
        let next_sequence = sequence
            .checked_add(1)
            .ok_or(ShieldAuditJournalError::SequenceExhausted)?;

        let event_key = RecordKey::new(event_key(sequence).to_vec())?;
        let metadata_key = RecordKey::new(METADATA_KEY.to_vec())?;
        let event_value = RecordValue::new(encode_event(sequence, event), MAX_RECORD_BYTES)?;
        let metadata_value = RecordValue::new(
            encode_metadata(next_sequence).to_vec(),
            METADATA_BYTES as u64,
        )?;

        let mut transaction = self.archive.begin_write()?;
        transaction.put(event_key, event_value)?;
        transaction.put(metadata_key, metadata_value)?;
        if let Err(error) = transaction.commit() {
            state.write_state_uncertain = true;
            return Err(ShieldAuditJournalError::Storage(error));
        }
        // A successful durable transaction commit is the storage durability
        // boundary. A second flush can fail after the record is already
        // committed, leaving callers uncertain whether an event was recorded.
        state.next_sequence = next_sequence;
        Ok(sequence)
    }

    /// Returns the newest events in chronological order, oldest first.
    pub fn read_recent(&self, limit: usize) -> Result<Vec<SecurityEvent>, ShieldAuditJournalError> {
        if limit == 0 || limit > MAX_RETAINED_EVENTS as usize {
            return Err(ShieldAuditJournalError::InvalidLimit);
        }
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let first_retained = state
            .next_sequence
            .saturating_sub(MAX_RETAINED_EVENTS)
            .max(1);
        let first = state
            .next_sequence
            .saturating_sub(limit as u64)
            .max(first_retained);
        let mut events = Vec::with_capacity((state.next_sequence - first) as usize);

        for sequence in first..state.next_sequence {
            let key = RecordKey::new(event_key(sequence).to_vec())?;
            let value = self
                .archive
                .get(&key)?
                .ok_or(ShieldAuditJournalError::InvalidRecord)?;
            events.push(decode_event(value.as_bytes(), sequence)?);
        }
        Ok(events)
    }

    /// Records a confirmed malware verdict from the trusted scan worker.
    ///
    /// Clean and incomplete results are deliberately not represented as
    /// malware events. The request's caller identity is not treated as the
    /// malware subject: the scan contract does not prove which process owns
    /// the inspected object, so the event subject remains Unknown. No path,
    /// signature string or fabricated evidence reference is persisted.
    pub fn append_scan_result(
        &self,
        result: &ScanResult,
    ) -> Result<Option<u64>, ShieldAuditJournalError> {
        if !matches!(result.verdict(), ScanVerdict::ThreatDetected { .. }) {
            return Ok(None);
        }

        let mut id = [0_u8; 16];
        fill(&mut id).map_err(|_| ShieldAuditJournalError::RandomSourceUnavailable)?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ShieldAuditJournalError::ClockUnavailable)?
            .as_millis()
            .try_into()
            .map_err(|_| ShieldAuditJournalError::ClockUnavailable)?;
        let event = SecurityEvent::new(
            id,
            timestamp,
            SecurityEventSource::MalwareScanner,
            SecurityEventKind::MalwareDetected,
            SecuritySubject::Unknown,
            SecuritySeverity::High,
            DetectionConfidence::Confirmed,
            Vec::new(),
        )
        .map_err(ShieldAuditJournalError::Event)?;

        self.append(&event).map(Some)
    }

    pub const fn maximum_retained_events() -> u64 {
        MAX_RETAINED_EVENTS
    }
}

impl crate::ShieldDependencyEventRecorder for ShieldAuditJournal {
    fn record_dependency_transition(
        &self,
        dependency: ShieldDependency,
        previous: Option<ShieldDependencyHealth>,
        current: ShieldDependencyHealth,
    ) -> std::io::Result<()> {
        if previous == Some(current)
            || (previous.is_none() && current == ShieldDependencyHealth::Healthy)
        {
            return Ok(());
        }

        let (kind, severity) = if current == ShieldDependencyHealth::Healthy {
            (
                SecurityEventKind::SecurityServiceRecovered,
                SecuritySeverity::Informational,
            )
        } else {
            let kind = match (dependency, current) {
                (ShieldDependency::Scanner, ShieldDependencyHealth::Unavailable) => {
                    SecurityEventKind::ScannerUnavailable
                }
                (ShieldDependency::ThreatDatabase, ShieldDependencyHealth::Unavailable) => {
                    SecurityEventKind::ThreatDatabaseUnavailable
                }
                (ShieldDependency::ThreatDatabase, ShieldDependencyHealth::Stale) => {
                    SecurityEventKind::ThreatDatabaseStale
                }
                (ShieldDependency::AuditPipeline, _) => SecurityEventKind::AuditPipelineDegraded,
                _ => SecurityEventKind::SecurityServiceDegraded,
            };
            let severity = if dependency == ShieldDependency::AuditPipeline
                || current == ShieldDependencyHealth::Unavailable
                || current == ShieldDependencyHealth::EventLoss
            {
                SecuritySeverity::High
            } else {
                SecuritySeverity::Medium
            };
            (kind, severity)
        };

        let mut id = [0_u8; 16];
        fill(&mut id).map_err(|error| std::io::Error::other(error.to_string()))?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| std::io::Error::other(error.to_string()))?
            .as_millis()
            .try_into()
            .map_err(|error: std::num::TryFromIntError| std::io::Error::other(error.to_string()))?;
        let event = SecurityEvent::new(
            id,
            timestamp,
            SecurityEventSource::ServiceHealth,
            kind,
            SecuritySubject::SystemService,
            severity,
            DetectionConfidence::High,
            Vec::new(),
        )
        .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
        self.append(&event)
            .map(|_| ())
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

impl crate::ShieldProtectionEventRecorder for ShieldAuditJournal {
    fn record_protection_transition(
        &self,
        previous: ShieldProtectionState,
        current: ShieldProtectionState,
    ) -> std::io::Result<()> {
        if previous == current {
            return Ok(());
        }

        let (kind, severity) = match current {
            ShieldProtectionState::Degraded(_) => (
                SecurityEventKind::SecurityServiceDegraded,
                SecuritySeverity::High,
            ),
            _ if matches!(previous, ShieldProtectionState::Degraded(_)) => (
                SecurityEventKind::SecurityServiceRecovered,
                SecuritySeverity::Informational,
            ),
            ShieldProtectionState::Active => (
                SecurityEventKind::ProtectionEnabled,
                SecuritySeverity::Informational,
            ),
            ShieldProtectionState::Disabled => (
                SecurityEventKind::ProtectionDisabled,
                SecuritySeverity::Informational,
            ),
            ShieldProtectionState::Starting | ShieldProtectionState::Stopping => return Ok(()),
        };

        let mut id = [0_u8; 16];
        fill(&mut id).map_err(|error| std::io::Error::other(error.to_string()))?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| std::io::Error::other(error.to_string()))?
            .as_millis()
            .try_into()
            .map_err(|error: std::num::TryFromIntError| std::io::Error::other(error.to_string()))?;
        let event = SecurityEvent::new(
            id,
            timestamp,
            SecurityEventSource::ServiceHealth,
            kind,
            SecuritySubject::SystemService,
            severity,
            DetectionConfidence::High,
            Vec::new(),
        )
        .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
        self.append(&event)
            .map(|_| ())
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

impl crate::BrokerEventRecorder for ShieldAuditJournal {
    fn record_authorization_denial(&self) -> std::io::Result<()> {
        let mut id = [0_u8; 16];
        fill(&mut id).map_err(|error| std::io::Error::other(error.to_string()))?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| std::io::Error::other(error.to_string()))?
            .as_millis()
            .try_into()
            .map_err(|error: std::num::TryFromIntError| std::io::Error::other(error.to_string()))?;
        let event = SecurityEvent::new(
            id,
            timestamp,
            SecurityEventSource::ApplicationBroker,
            SecurityEventKind::UnauthorizedCapabilityUse,
            SecuritySubject::Unknown,
            SecuritySeverity::Medium,
            DetectionConfidence::High,
            Vec::new(),
        )
        .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
        self.append(&event)
            .map(|_| ())
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

impl crate::ScanEventRecorder for ShieldAuditJournal {
    fn record_scan_result(&self, result: &ScanResult) -> std::io::Result<()> {
        self.append_scan_result(result)
            .map(|_| ())
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

fn event_key(sequence: u64) -> [u8; EVENT_KEY_BYTES] {
    let mut key = [0_u8; EVENT_KEY_BYTES];
    key[..6].copy_from_slice(EVENT_KEY_PREFIX);
    let slot = sequence % MAX_RETAINED_EVENTS;
    let digits = format!("{slot:04}");
    key[6..].copy_from_slice(digits.as_bytes());
    key
}

fn encode_metadata(next_sequence: u64) -> [u8; METADATA_BYTES] {
    let mut bytes = [0_u8; METADATA_BYTES];
    bytes[..4].copy_from_slice(METADATA_MAGIC);
    bytes[4] = FORMAT_VERSION;
    bytes[5..13].copy_from_slice(&next_sequence.to_be_bytes());
    bytes
}

fn decode_metadata(bytes: &[u8]) -> Result<u64, ShieldAuditJournalError> {
    if bytes.len() != METADATA_BYTES || &bytes[..4] != METADATA_MAGIC || bytes[4] != FORMAT_VERSION
    {
        return Err(ShieldAuditJournalError::InvalidMetadata);
    }
    let next = u64::from_be_bytes(
        bytes[5..13]
            .try_into()
            .map_err(|_| ShieldAuditJournalError::InvalidMetadata)?,
    );
    if next == 0 {
        return Err(ShieldAuditJournalError::InvalidMetadata);
    }
    Ok(next)
}

fn encode_event(sequence: u64, event: &SecurityEvent) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(FIXED_RECORD_BYTES + event.evidence().len() * 16);
    bytes.extend_from_slice(RECORD_MAGIC);
    bytes.push(FORMAT_VERSION);
    bytes.extend_from_slice(&sequence.to_be_bytes());
    bytes.extend_from_slice(event.id());
    bytes.extend_from_slice(&event.occurred_at_unix_ms().to_be_bytes());
    bytes.push(encode_source(event.source()));
    bytes.push(encode_kind(event.kind()));
    match event.subject() {
        SecuritySubject::Unknown => bytes.extend_from_slice(&[0; 21]),
        SecuritySubject::SystemService => {
            bytes.push(1);
            bytes.extend_from_slice(&[0; 20]);
        }
        SecuritySubject::Process(subject) => {
            bytes.push(2);
            bytes.extend_from_slice(&subject.pid().to_be_bytes());
            bytes.extend_from_slice(&subject.uid().to_be_bytes());
            bytes.extend_from_slice(&subject.gid().to_be_bytes());
            bytes.extend_from_slice(&subject.process_start_time().to_be_bytes());
        }
    }
    bytes.push(event.severity() as u8);
    bytes.push(event.confidence() as u8);
    bytes.push(event.evidence().len() as u8);
    for reference in event.evidence() {
        bytes.extend_from_slice(reference.as_bytes());
    }
    bytes
}

fn decode_event(
    bytes: &[u8],
    expected_sequence: u64,
) -> Result<SecurityEvent, ShieldAuditJournalError> {
    if bytes.len() < FIXED_RECORD_BYTES
        || bytes.len() > MAX_RECORD_BYTES as usize
        || &bytes[..4] != RECORD_MAGIC
        || bytes[4] != FORMAT_VERSION
        || u64::from_be_bytes(
            bytes[5..13]
                .try_into()
                .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
        ) != expected_sequence
    {
        return Err(ShieldAuditJournalError::InvalidRecord);
    }
    let evidence_count = bytes[62] as usize;
    if evidence_count > 16 || bytes.len() != FIXED_RECORD_BYTES + evidence_count * 16 {
        return Err(ShieldAuditJournalError::InvalidRecord);
    }
    let id: [u8; 16] = bytes[13..29]
        .try_into()
        .map_err(|_| ShieldAuditJournalError::InvalidRecord)?;
    let timestamp = u64::from_be_bytes(
        bytes[29..37]
            .try_into()
            .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
    );
    let source = decode_source(bytes[37]).ok_or(ShieldAuditJournalError::InvalidRecord)?;
    let kind = decode_kind(bytes[38]).ok_or(ShieldAuditJournalError::InvalidRecord)?;
    let subject = match bytes[39] {
        0 if bytes[40..60].iter().all(|byte| *byte == 0) => SecuritySubject::Unknown,
        1 if bytes[40..60].iter().all(|byte| *byte == 0) => SecuritySubject::SystemService,
        2 => {
            let pid = u32::from_be_bytes(
                bytes[40..44]
                    .try_into()
                    .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
            );
            let uid = u32::from_be_bytes(
                bytes[44..48]
                    .try_into()
                    .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
            );
            let gid = u32::from_be_bytes(
                bytes[48..52]
                    .try_into()
                    .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
            );
            let start = u64::from_be_bytes(
                bytes[52..60]
                    .try_into()
                    .map_err(|_| ShieldAuditJournalError::InvalidRecord)?,
            );
            SecuritySubject::Process(
                SubjectIdentity::new(pid, uid, gid, start)
                    .map_err(ShieldAuditJournalError::Event)?,
            )
        }
        _ => return Err(ShieldAuditJournalError::InvalidRecord),
    };
    let severity = decode_severity(bytes[60]).ok_or(ShieldAuditJournalError::InvalidRecord)?;
    let confidence = decode_confidence(bytes[61]).ok_or(ShieldAuditJournalError::InvalidRecord)?;
    let mut evidence = Vec::with_capacity(evidence_count);
    let (chunks, _) = bytes[63..].as_chunks::<16>();
    for chunk in chunks {
        evidence.push(EvidenceReference::new(*chunk).map_err(ShieldAuditJournalError::Event)?);
    }
    SecurityEvent::new(
        id, timestamp, source, kind, subject, severity, confidence, evidence,
    )
    .map_err(ShieldAuditJournalError::Event)
}

fn encode_source(value: SecurityEventSource) -> u8 {
    match value {
        SecurityEventSource::LinuxAudit => 1,
        SecurityEventSource::FileIntegrity => 2,
        SecurityEventSource::ProcessMonitor => 3,
        SecurityEventSource::MalwareScanner => 4,
        SecurityEventSource::ApplicationBroker => 5,
        SecurityEventSource::ServiceHealth => 6,
        SecurityEventSource::PolicyEngine => 7,
    }
}

fn decode_source(value: u8) -> Option<SecurityEventSource> {
    Some(match value {
        1 => SecurityEventSource::LinuxAudit,
        2 => SecurityEventSource::FileIntegrity,
        3 => SecurityEventSource::ProcessMonitor,
        4 => SecurityEventSource::MalwareScanner,
        5 => SecurityEventSource::ApplicationBroker,
        6 => SecurityEventSource::ServiceHealth,
        7 => SecurityEventSource::PolicyEngine,
        _ => return None,
    })
}

fn encode_kind(value: SecurityEventKind) -> u8 {
    match value {
        SecurityEventKind::ExecutionRequested => 1,
        SecurityEventKind::ExecutionBlocked => 2,
        SecurityEventKind::MalwareDetected => 3,
        SecurityEventKind::ProtectedFileChanged => 4,
        SecurityEventKind::UnauthorizedPrivilegeTransition => 5,
        SecurityEventKind::UnauthorizedCapabilityUse => 6,
        SecurityEventKind::SuspiciousProcessRelationship => 7,
        SecurityEventKind::PersistenceChange => 8,
        SecurityEventKind::SecurityServiceDegraded => 9,
        SecurityEventKind::AuditPipelineDegraded => 10,
        SecurityEventKind::PolicyViolation => 11,
        SecurityEventKind::ProtectionEnabled => 12,
        SecurityEventKind::ProtectionDisabled => 13,
        SecurityEventKind::SecurityServiceRecovered => 14,
        SecurityEventKind::ScannerUnavailable => 15,
        SecurityEventKind::ThreatDatabaseUnavailable => 16,
        SecurityEventKind::ThreatDatabaseStale => 17,
    }
}

fn decode_kind(value: u8) -> Option<SecurityEventKind> {
    Some(match value {
        1 => SecurityEventKind::ExecutionRequested,
        2 => SecurityEventKind::ExecutionBlocked,
        3 => SecurityEventKind::MalwareDetected,
        4 => SecurityEventKind::ProtectedFileChanged,
        5 => SecurityEventKind::UnauthorizedPrivilegeTransition,
        6 => SecurityEventKind::UnauthorizedCapabilityUse,
        7 => SecurityEventKind::SuspiciousProcessRelationship,
        8 => SecurityEventKind::PersistenceChange,
        9 => SecurityEventKind::SecurityServiceDegraded,
        10 => SecurityEventKind::AuditPipelineDegraded,
        11 => SecurityEventKind::PolicyViolation,
        12 => SecurityEventKind::ProtectionEnabled,
        13 => SecurityEventKind::ProtectionDisabled,
        14 => SecurityEventKind::SecurityServiceRecovered,
        15 => SecurityEventKind::ScannerUnavailable,
        16 => SecurityEventKind::ThreatDatabaseUnavailable,
        17 => SecurityEventKind::ThreatDatabaseStale,
        _ => return None,
    })
}

fn decode_severity(value: u8) -> Option<SecuritySeverity> {
    Some(match value {
        0 => SecuritySeverity::Informational,
        1 => SecuritySeverity::Low,
        2 => SecuritySeverity::Medium,
        3 => SecuritySeverity::High,
        4 => SecuritySeverity::Critical,
        _ => return None,
    })
}

fn decode_confidence(value: u8) -> Option<DetectionConfidence> {
    Some(match value {
        1 => DetectionConfidence::Low,
        2 => DetectionConfidence::Moderate,
        3 => DetectionConfidence::High,
        4 => DetectionConfidence::Confirmed,
        _ => return None,
    })
}
