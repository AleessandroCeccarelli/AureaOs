// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only Linux Audit multicast ingestion.

mod correlator;
mod fields;
mod ingestion;
mod netlink;
mod record;
mod subject;

pub use correlator::{
    AUDIT_EOE_MESSAGE_TYPE, AuditEvent, AuditEventCorrelator, AuditEventCorrelatorConfig,
    AuditEventCorrelatorError, AuditEventKey, AuditEventState, AuditRecord, AuditRecordParseError,
    MAX_AUDIT_RECORD_BYTES, MAX_PENDING_AUDIT_RECORDS, MAX_RECORDS_PER_AUDIT_EVENT,
    AuditRecordKind,
};
pub use fields::{AuditFieldParseError, AuditNumericFields, parse_numeric_fields};
pub use ingestion::{AuditIngestionBatch, LinuxAuditIngestor, LinuxAuditIngestorError};
pub use netlink::{AUDIT_READLOG_GROUP, LinuxAuditSource, LinuxAuditSourceError};
pub use subject::{AuditSubjectError, resolve_event_subject};
pub use record::{
    AuditNetlinkMessage, AuditRecordError, MAX_AUDIT_DATAGRAM_BYTES, parse_audit_datagram,
};
