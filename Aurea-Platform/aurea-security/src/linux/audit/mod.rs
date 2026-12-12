// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only Linux Audit multicast ingestion.

mod netlink;
mod record;

pub use netlink::{LinuxAuditSource, LinuxAuditSourceError, AUDIT_READLOG_GROUP};
pub use record::{
    parse_audit_datagram, AuditNetlinkMessage, AuditRecordError,
    MAX_AUDIT_DATAGRAM_BYTES,
};
