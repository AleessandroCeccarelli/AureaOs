// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only Linux Audit multicast ingestion.

mod correlator;
mod netlink;
mod record;

pub use correlator::{
    AuditEvent, AuditEventCorrelator, AuditEventCorrelatorConfig, AuditEventCorrelatorError,
    AuditEventKey, AuditEventState, AuditRecord, AuditRecordParseError, AUDIT_EOE_MESSAGE_TYPE,
    MAX_AUDIT_RECORD_BYTES,
    MAX_PENDING_AUDIT_RECORDS, MAX_RECORDS_PER_AUDIT_EVENT,
};
pub use netlink::{AUDIT_READLOG_GROUP, LinuxAuditSource, LinuxAuditSourceError};
pub use record::{
    AuditNetlinkMessage, AuditRecordError, MAX_AUDIT_DATAGRAM_BYTES, parse_audit_datagram,
};
