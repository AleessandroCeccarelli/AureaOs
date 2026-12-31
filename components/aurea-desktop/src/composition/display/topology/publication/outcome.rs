// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable in-memory evidence for partial per-device publication outcomes.

use std::{error::Error, fmt};

use aurea_display::DisplayOutput;
use aurea_drm::DrmDeviceIdentity;

/// Outputs successfully published before a later device failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayTopologyPublicationCommit {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) outputs: Vec<DisplayOutput>,
}

/// Publication stopped at this device. Earlier commits are retained verbatim;
/// they are not described as rolled back or silently discarded.
#[derive(Debug)]
pub(crate) struct DisplayTopologyPublicationError {
    pub(crate) failed_device: DrmDeviceIdentity,
    pub(crate) source: std::io::Error,
    pub(crate) committed: Vec<DisplayTopologyPublicationCommit>,
}

impl fmt::Display for DisplayTopologyPublicationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Display topology publication failed on device {} after {} device commit(s): {}",
            self.failed_device,
            self.committed.len(),
            self.source
        )
    }
}

impl Error for DisplayTopologyPublicationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}
