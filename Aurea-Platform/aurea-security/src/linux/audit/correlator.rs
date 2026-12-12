// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit event correlation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded correlation of multi-record Linux Audit events.
//!
//! The correlator does not interpret record payload fields or create trusted
//! SecurityEvent values. It groups raw records by the kernel audit timestamp
//! and serial found in msg=audit(seconds.fraction:serial). Linux emits
//! AUDIT_EOE as a separate Netlink message with an empty payload, so that
//! marker cannot safely identify which interleaved event should be closed.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::record::AuditNetlinkMessage;

/// Linux UAPI AUDIT_EOE message type; its Netlink payload is empty.
pub const AUDIT_EOE_MESSAGE_TYPE: u16 = 1320;

/// Maximum individual audit record payload accepted by the correlator.
pub const MAX_AUDIT_RECORD_BYTES: usize = 8_560;
/// Maximum records retained for one event.
pub const MAX_RECORDS_PER_AUDIT_EVENT: usize = 128;
/// Hard cap on all records retained across pending events (about 8.4 MiB).
pub const MAX_PENDING_AUDIT_RECORDS: usize = 1_024;

/// Stable key shared by every record belonging to one kernel audit event.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AuditEventKey {
    timestamp: String,
    serial: u64,
}

impl AuditEventKey {
    pub fn timestamp(&self) -> &str {
        &self.timestamp
    }

    /// Return the event timestamp as Unix nanoseconds without floating-point
    /// conversion. The parser accepts at most nine fractional digits, so
    /// padding to nanoseconds is exact. Overflow is reported as None.
    pub fn timestamp_unix_nanos(&self) -> Option<u128> {
        let (seconds, fraction) = match self.timestamp.split_once('.') {
            Some((seconds, fraction)) => (seconds, fraction),
            None => (self.timestamp.as_str(), ""),
        };
        let seconds = seconds.parse::<u128>().ok()?;
        let fractional_nanos = if fraction.is_empty() {
            0
        } else {
            let value = fraction.parse::<u32>().ok()?;
            let scale = 10u32.checked_pow((9usize.checked_sub(fraction.len())?) as u32)?;
            u128::from(value.checked_mul(scale)?)
        };
        seconds
            .checked_mul(1_000_000_000)?
            .checked_add(fractional_nanos)
    }

    pub fn serial(&self) -> u64 {
        self.serial
    }
}

/// Coarse classification of a kernel Audit record type.
///
/// This classifies only the record header. It does not interpret payload
/// fields or imply that the record is sufficient evidence by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditRecordKind {
    Syscall,
    Execve,
    Path,
    Cwd,
    Proctitle,
    Avc,
    UserAuthentication,
    UserLogin,
    UserCommand,
    ConfigurationChange,
    Other,
}

/// A validated, bounded raw Audit record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditRecord {
    record_type: String,
    kind: AuditRecordKind,
    payload: Vec<u8>,
}

impl AuditRecord {
    pub fn record_type(&self) -> &str {
        &self.record_type
    }
    pub const fn kind(&self) -> AuditRecordKind {
        self.kind
    }
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

/// Why an event was emitted by the correlator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditEventState {
    TimedOut,
    CapacityEvicted,
    RecordLimitExceeded,
}

/// Correlated records. Incomplete states must never be treated as complete.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditEvent {
    key: AuditEventKey,
    records: Vec<AuditRecord>,
    state: AuditEventState,
}

impl AuditEvent {
    /// All currently emitted events are incomplete: AUDIT_EOE cannot be
    /// associated with an individual interleaved event, so timeout and
    /// eviction are not proof that the record set is complete.
    pub const fn is_incomplete(&self) -> bool {
        true
    }

    pub fn key(&self) -> &AuditEventKey {
        &self.key
    }
    pub fn records(&self) -> &[AuditRecord] {
        &self.records
    }
    pub fn state(&self) -> AuditEventState {
        self.state
    }
}

/// Limits for the in-memory event correlator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuditEventCorrelatorConfig {
    max_pending_events: usize,
    event_timeout: Duration,
}

impl AuditEventCorrelatorConfig {
    pub fn new(
        max_pending_events: usize,
        event_timeout: Duration,
    ) -> Result<Self, AuditEventCorrelatorError> {
        if max_pending_events == 0 || event_timeout.is_zero() {
            return Err(AuditEventCorrelatorError::InvalidConfiguration);
        }
        if max_pending_events > 16_384 {
            return Err(AuditEventCorrelatorError::CapacityTooLarge);
        }
        Ok(Self {
            max_pending_events,
            event_timeout,
        })
    }
}

impl Default for AuditEventCorrelatorConfig {
    fn default() -> Self {
        Self {
            max_pending_events: 2_048,
            event_timeout: Duration::from_secs(2),
        }
    }
}

struct PendingAuditEvent {
    records: Vec<AuditRecord>,
    last_seen: Instant,
}

/// Bounded, time-limited correlator for kernel Audit records.
pub struct AuditEventCorrelator {
    config: AuditEventCorrelatorConfig,
    pending: HashMap<AuditEventKey, PendingAuditEvent>,
    pending_record_count: usize,
}

impl AuditEventCorrelator {
    pub fn new(config: AuditEventCorrelatorConfig) -> Self {
        Self {
            config,
            pending: HashMap::new(),
            pending_record_count: 0,
        }
    }

    /// Add one Netlink message. AUDIT_EOE has no event identifier, so it is
    /// treated only as an opportunity to expire inactive events; it never
    /// completes an arbitrary pending event. Returns zero or more timed-out
    /// or evicted events while enforcing the configured memory and time bounds.
    pub fn push(
        &mut self,
        message: AuditNetlinkMessage,
        now: Instant,
    ) -> Result<Vec<AuditEvent>, AuditEventCorrelatorError> {
        // Linux AUDIT_EOE (1320) is emitted with an empty payload. It carries
        // no timestamp/serial, so it cannot be associated safely with one of
        // several interleaved pending events. Never guess based on map order.
        if message.message_type() == AUDIT_EOE_MESSAGE_TYPE {
            return Ok(self.expire(now));
        }

        // Validate before expiring so a malformed message cannot cause the
        // caller to lose already-expired events returned by this operation.
        let record = parse_record(message.payload())?;
        let key = parse_event_key(&record.payload)?;
        let mut emitted = self.expire(now);

        while self.pending_record_count >= MAX_PENDING_AUDIT_RECORDS {
            let oldest_key = self
                .pending
                .iter()
                .min_by_key(|(_, pending)| pending.last_seen)
                .map(|(key, _)| key.clone());
            let Some(oldest_key) = oldest_key else {
                break;
            };
            if let Some(oldest) = self.pending.remove(&oldest_key) {
                self.pending_record_count = self
                    .pending_record_count
                    .saturating_sub(oldest.records.len());
                emitted.push(AuditEvent {
                    key: oldest_key,
                    records: oldest.records,
                    state: AuditEventState::CapacityEvicted,
                });
            }
        }

        if !self.pending.contains_key(&key) && self.pending.len() >= self.config.max_pending_events
        {
            if let Some(oldest_key) = self
                .pending
                .iter()
                .min_by_key(|(_, pending)| pending.last_seen)
                .map(|(key, _)| key.clone())
            {
                if let Some(oldest) = self.pending.remove(&oldest_key) {
                    self.pending_record_count = self
                        .pending_record_count
                        .saturating_sub(oldest.records.len());
                    emitted.push(AuditEvent {
                        key: oldest_key,
                        records: oldest.records,
                        state: AuditEventState::CapacityEvicted,
                    });
                }
            }
        }

        if self
            .pending
            .get(&key)
            .is_some_and(|pending| pending.records.len() >= MAX_RECORDS_PER_AUDIT_EVENT)
        {
            let old = self
                .pending
                .remove(&key)
                .expect("pending event was present");
            self.pending_record_count = self.pending_record_count.saturating_sub(old.records.len());
            emitted.push(AuditEvent {
                key,
                records: old.records,
                state: AuditEventState::RecordLimitExceeded,
            });
            return Ok(emitted);
        }

        {
            let pending = self
                .pending
                .entry(key.clone())
                .or_insert_with(|| PendingAuditEvent {
                    records: Vec::new(),
                    last_seen: now,
                });
            pending.last_seen = now;
            pending.records.push(record);
        }
        self.pending_record_count += 1;

        Ok(emitted)
    }

    /// Emit and remove events whose inactivity timeout has elapsed.
    pub fn expire(&mut self, now: Instant) -> Vec<AuditEvent> {
        let expired_keys: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, pending)| {
                now.saturating_duration_since(pending.last_seen) >= self.config.event_timeout
            })
            .map(|(key, _)| key.clone())
            .collect();

        expired_keys
            .into_iter()
            .filter_map(|key| {
                self.pending.remove(&key).map(|pending| {
                    self.pending_record_count = self
                        .pending_record_count
                        .saturating_sub(pending.records.len());
                    AuditEvent {
                        key,
                        records: pending.records,
                        state: AuditEventState::TimedOut,
                    }
                })
            })
            .collect()
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn pending_record_count(&self) -> usize {
        self.pending_record_count
    }
}

fn parse_record(payload: &[u8]) -> Result<AuditRecord, AuditRecordParseError> {
    if payload.is_empty() {
        return Err(AuditRecordParseError::Empty);
    }
    if payload.len() > MAX_AUDIT_RECORD_BYTES {
        return Err(AuditRecordParseError::TooLarge);
    }
    let text = std::str::from_utf8(payload).map_err(|_| AuditRecordParseError::InvalidUtf8)?;
    let value = text
        .strip_prefix("type=")
        .ok_or(AuditRecordParseError::MissingType)?;
    let (record_type, _) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
    if record_type.is_empty()
        || record_type.len() > 64
        || !record_type
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(AuditRecordParseError::InvalidType);
    }
    let kind = match record_type {
        "SYSCALL" => AuditRecordKind::Syscall,
        "EXECVE" => AuditRecordKind::Execve,
        "PATH" => AuditRecordKind::Path,
        "CWD" => AuditRecordKind::Cwd,
        "PROCTITLE" => AuditRecordKind::Proctitle,
        "AVC" | "USER_AVC" => AuditRecordKind::Avc,
        "USER_AUTH" => AuditRecordKind::UserAuthentication,
        "USER_LOGIN" => AuditRecordKind::UserLogin,
        "USER_CMD" => AuditRecordKind::UserCommand,
        "CONFIG_CHANGE" => AuditRecordKind::ConfigurationChange,
        _ => AuditRecordKind::Other,
    };
    Ok(AuditRecord {
        record_type: record_type.to_owned(),
        kind,
        payload: payload.to_vec(),
    })
}

fn parse_event_key(payload: &[u8]) -> Result<AuditEventKey, AuditRecordParseError> {
    let text = std::str::from_utf8(payload).map_err(|_| AuditRecordParseError::InvalidUtf8)?;
    let after_type = text
        .strip_prefix("type=")
        .ok_or(AuditRecordParseError::MissingType)?;
    let (_, after_record_type) = after_type
        .split_once(' ')
        .ok_or(AuditRecordParseError::MissingEventId)?;
    let tail = after_record_type
        .strip_prefix("msg=audit(")
        .ok_or(AuditRecordParseError::MissingEventId)?;
    let end = tail
        .find("):")
        .ok_or(AuditRecordParseError::MalformedEventId)?;
    let value = &tail[..end];
    let (timestamp, serial) = value
        .rsplit_once(':')
        .ok_or(AuditRecordParseError::MalformedEventId)?;
    let valid_timestamp = if let Some((seconds, fraction)) = timestamp.split_once('.') {
        !seconds.is_empty()
            && !fraction.is_empty()
            && seconds.bytes().all(|b| b.is_ascii_digit())
            && fraction.bytes().all(|b| b.is_ascii_digit())
            && fraction.len() <= 9
    } else {
        !timestamp.is_empty() && timestamp.bytes().all(|b| b.is_ascii_digit())
    };
    if timestamp.len() > 32 || !valid_timestamp {
        return Err(AuditRecordParseError::MalformedEventId);
    }
    if timestamp.matches('.').count() > 1 {
        return Err(AuditRecordParseError::MalformedEventId);
    }
    let serial = serial
        .parse::<u64>()
        .map_err(|_| AuditRecordParseError::MalformedEventId)?;
    Ok(AuditEventKey {
        timestamp: timestamp.to_owned(),
        serial,
    })
}

/// Validation errors for raw Audit record payloads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditRecordParseError {
    Empty,
    TooLarge,
    InvalidUtf8,
    MissingType,
    InvalidType,
    MissingEventId,
    MalformedEventId,
}

impl std::fmt::Display for AuditRecordParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid Linux Audit record payload: {self:?}")
    }
}
impl std::error::Error for AuditRecordParseError {}

/// Configuration and record errors for event correlation.
#[derive(Debug)]
pub enum AuditEventCorrelatorError {
    InvalidConfiguration,
    CapacityTooLarge,
    InvalidRecord(AuditRecordParseError),
}

impl std::fmt::Display for AuditEventCorrelatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfiguration => {
                write!(f, "Audit correlator capacity and timeout must be nonzero")
            }
            Self::CapacityTooLarge => write!(f, "Audit correlator capacity exceeds its hard limit"),
            Self::InvalidRecord(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for AuditEventCorrelatorError {}

impl From<AuditRecordParseError> for AuditEventCorrelatorError {
    fn from(error: AuditRecordParseError) -> Self {
        Self::InvalidRecord(error)
    }
}
