// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::transport_evidence::DisplayGpuThunderboltState;

/// Last accepted transport observation for one exact DRM device identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayGpuTransportLifecycleEntry {
    identity: DrmDeviceIdentity,
    state: DisplayGpuThunderboltState,
    transport_revision: Option<u64>,
}

impl DisplayGpuTransportLifecycleEntry {
    pub(crate) const fn identity(self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) const fn state(self) -> DisplayGpuThunderboltState {
        self.state
    }

    pub(crate) const fn transport_revision(self) -> Option<u64> {
        self.transport_revision
    }
}

/// Worker-owned cache of accepted GPU transport evidence. It does not own
/// devices and must never trigger admission, disable, or teardown by itself.
#[derive(Default)]
pub(crate) struct DisplayGpuTransportLifecycleState {
    entries: Vec<DisplayGpuTransportLifecycleEntry>,
}

impl DisplayGpuTransportLifecycleState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn entries(&self) -> &[DisplayGpuTransportLifecycleEntry] {
        &self.entries
    }

    pub(crate) fn replace(&mut self, entries: Vec<DisplayGpuTransportLifecycleEntry>) {
        self.entries = entries;
    }
}
