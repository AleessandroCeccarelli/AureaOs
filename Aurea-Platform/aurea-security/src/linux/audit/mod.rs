// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only Linux Audit multicast ingestion.

mod correlator;
mod netlink;
mod record;

pub use correlator::{AuditEvent, AuditEventKey, AuditEventState, AuditRecord, AuditRecordParseError, AuditEventCorrelator, AuditEventCorrelatorConfig, AuditEventCorrelatorError, AuditRecordParseError};
pub use netlink::{AUDIT_READLOG_GROUP, LinuxAuditSource, LinuxAuditSourceError};
pub use record::{
    AuditNetlinkMessage, AuditRecordError, MAX_AUDIT_DATAGRAM_BYTES, parse_audit_datagram,
};
