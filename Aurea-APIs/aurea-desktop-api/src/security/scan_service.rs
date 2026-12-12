// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application-facing Shield scan contract
// Copyright (C) 2026 Alessandro Ceccarelli

//! Engine-independent scan interface for trusted application integrations.
//!
//! Implementations enforce application authorization and consent separately.
//! The caller supplies an already-open readable object, never a pathname to
//! be resolved by a privileged scanner.

use std::{io, os::fd::BorrowedFd};

use super::{ScanIncompleteReason, ScanSignatureId, ScanTrigger, ScanWorkClass};

/// Application-visible scan outcome. Incomplete is never equivalent to clean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShieldScanOutcome {
    Clean,
    ThreatDetected { signature_id: ScanSignatureId },
    Incomplete { reason: ScanIncompleteReason },
}

/// Operations provided by the system's Shield scanning service.
pub trait ShieldScanService: Send + Sync {
    /// Scans one already-open read-only regular file.
    ///
    /// The implementation must not take ownership of the supplied descriptor.
    fn scan_open_file(
        &self,
        file: BorrowedFd<'_>,
        trigger: ScanTrigger,
        work_class: ScanWorkClass,
    ) -> io::Result<ShieldScanOutcome>;
}
