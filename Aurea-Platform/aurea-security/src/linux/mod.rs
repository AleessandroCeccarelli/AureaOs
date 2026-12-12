// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux security adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only adapters over Linux kernel interfaces.

mod audit;
mod process_identity;

pub use audit::{
    AUDIT_READLOG_GROUP, AuditFieldParseError, AuditIngestionBatch, AuditNetlinkMessage,
    AuditNumericFields, AuditRecordError, AuditSubjectError,
    AuditRecordKind,
    LinuxAuditIngestor, LinuxAuditIngestorError, LinuxAuditSource, parse_numeric_fields, LinuxAuditSourceError,
    MAX_AUDIT_DATAGRAM_BYTES, parse_audit_datagram, resolve_event_subject,
};

pub use process_identity::{LinuxProcessIdentityResolver, ProcessIdentityError};
