// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One session-owned DRM descriptor and its dependent-resource ledger.

use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{DrmDeviceLifecycle, DrmDeviceResource, LinuxDrmDevice};
use aurea_session::SessionDevice;

pub(super) struct ManagedDrmDevice {
    device: LinuxDrmDevice<SessionDevice>,
    lifecycle: DrmDeviceLifecycle,
}

impl ManagedDrmDevice {
    pub(super) fn open(device: SessionDevice, identity: DrmDeviceIdentity) -> Self {
        let mut lifecycle = DrmDeviceLifecycle::new();
        // A newly acquired session descriptor starts a new device generation.
        lifecycle.open().expect("new DRM lifecycle must be closed");
        Self {
            device: LinuxDrmDevice::from_session_descriptor(device, identity),
            lifecycle,
        }
    }

    pub(super) fn identity(&self) -> DrmDeviceIdentity {
        self.device.identity()
    }

    pub(super) fn acquire(&mut self, resource: DrmDeviceResource) -> Result<(), aurea_kms::DrmDeviceLifecycleError> {
        self.lifecycle.acquire(resource)
    }

    pub(super) fn release(&mut self, resource: DrmDeviceResource) -> Result<(), aurea_kms::DrmDeviceLifecycleError> {
        self.lifecycle.release(resource)
    }

    pub(super) fn begin_close(&mut self) -> Result<(), aurea_kms::DrmDeviceLifecycleError> {
        self.lifecycle.begin_close()
    }

    pub(super) fn finish_close(&mut self) -> Result<(), aurea_kms::DrmDeviceLifecycleError> {
        self.lifecycle.closed()
    }

    pub(super) fn into_session_device(self) -> SessionDevice {
        self.device.into_descriptor()
    }

    pub(super) fn linux_device(&self) -> &LinuxDrmDevice<SessionDevice> {
        &self.device
    }
}
