// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux security adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only adapters over Linux kernel interfaces.

mod audit;
mod process_identity;

pub use audit::{
    parse_audit_datagram, AuditNetlinkMessage, AuditRecordError, LinuxAuditSource,
    LinuxAuditSourceError, AUDIT_READLOG_GROUP, MAX_AUDIT_DATAGRAM_BYTES,
};

pub use process_identity::{LinuxProcessIdentityResolver, ProcessIdentityError};
