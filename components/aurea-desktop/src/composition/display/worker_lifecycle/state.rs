// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_display::DisplayOutputId;
use aurea_drm::DrmDeviceIdentity;

/// Exact output generations detached from one device whose resource
/// retirement has not yet completed. This is worker-lifetime recovery state.
pub(crate) struct DisplayPendingScanoutRetirement {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) outputs: Vec<(DisplayOutputId, u64)>,
}

/// Recovery state shared by hotplug and final worker teardown. Entries are
/// keyed by exact DRM identity and never overwritten by another device.
#[derive(Default)]
pub(crate) struct DisplayWorkerLifecycleState {
    pending_retirements: Vec<DisplayPendingScanoutRetirement>,
    pending_teardowns: Vec<DrmDeviceIdentity>,
}

impl DisplayWorkerLifecycleState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn pending_teardown(&self, identity: DrmDeviceIdentity) -> bool {
        self.pending_teardowns.contains(&identity)
    }

    pub(crate) fn has_pending_recovery(&self) -> bool {
        !self.pending_teardowns.is_empty() || !self.pending_retirements.is_empty()
    }

    pub(crate) fn request_teardown(&mut self, identity: DrmDeviceIdentity) {
        if !self.pending_teardowns.contains(&identity) {
            self.pending_teardowns.push(identity);
        }
    }

    pub(crate) fn complete_teardown(&mut self, identity: DrmDeviceIdentity) {
        self.pending_teardowns
            .retain(|candidate| *candidate != identity);
    }

    pub(crate) fn pending_retirement(
        &self,
        identity: DrmDeviceIdentity,
    ) -> Option<&[(DisplayOutputId, u64)]> {
        self.pending_retirements
            .iter()
            .find(|pending| pending.device == identity)
            .map(|pending| pending.outputs.as_slice())
    }

    pub(crate) fn retain_retirement(
        &mut self,
        identity: DrmDeviceIdentity,
        outputs: Vec<(DisplayOutputId, u64)>,
    ) {
        if let Some(pending) = self
            .pending_retirements
            .iter_mut()
            .find(|pending| pending.device == identity)
        {
            pending.outputs = outputs;
        } else {
            self.pending_retirements
                .push(DisplayPendingScanoutRetirement {
                    device: identity,
                    outputs,
                });
        }
    }

    pub(crate) fn complete_retirement(&mut self, identity: DrmDeviceIdentity) {
        self.pending_retirements
            .retain(|pending| pending.device != identity);
    }
}
