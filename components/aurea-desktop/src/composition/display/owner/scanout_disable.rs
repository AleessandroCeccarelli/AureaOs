// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped physical scanout-disable preparation and submission.

use aurea_display::{
    DisplayOutputRegistry, DisplayScanoutDetachedOutput,
};
use aurea_kms::{
    DrmScanoutStateSnapshot, KmsScanoutDisableObjects,
    ValidatedScanoutDisableBatchRequest, build_scanout_disable_batch_plan,
    scan_physical_scanout_state, validate_scanout_disable_batch_plan,
};

use super::{DesktopDisplayRuntime, DisplayDeviceOwner};
use std::io;

impl DisplayDeviceOwner {
    /// Builds and TEST_ONLY-validates one device-wide disable request from a
    /// fresh physical snapshot of this Session-admitted DRM descriptor.
    ///
    /// The caller supplies the exact connector/plane grouping for each CRTC;
    /// Display later checks that it matches the complete published output and
    /// scanout-membership registries before allowing submission.
    pub(crate) fn prepare_scanout_disable_batch(
        &self,
        objects: &[KmsScanoutDisableObjects<'_>],
    ) -> io::Result<ValidatedScanoutDisableBatchRequest> {
        let generation = {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                io::Error::other("Display runtime is already borrowed")
            })?;
            match runtime.state() {
                aurea_display::DisplayDeviceState::Active { generation } => generation,
                _ => return Err(io::Error::other("Display device is not active")),
            }
        };
        let device = self.drm_device.as_ref().ok_or_else(|| {
            io::Error::other("Session-derived DRM descriptor is unavailable")
        })?;
        let snapshot: DrmScanoutStateSnapshot =
            scan_physical_scanout_state(device, generation)
                .map_err(|error| io::Error::other(format!(
                    "unable to capture physical DRM scanout state: {error}"
                )))?;
        if snapshot.device_identity() != self.identity {
            return Err(io::Error::other(
                "physical scanout snapshot belongs to another DRM device",
            ));
        }
        let plan = build_scanout_disable_batch_plan(&snapshot, objects)
            .map_err(|error| io::Error::other(format!(
                "unable to prepare physical scanout-disable batch: {error}"
            )))?;
        validate_scanout_disable_batch_plan(device, &plan)
            .map_err(|error| io::Error::other(format!(
                "physical scanout-disable TEST_ONLY validation failed: {error}"
            )))
    }

    /// Submits an already TEST_ONLY-validated batch through the Display
    /// runtime. The runtime rechecks the exact output generations and complete
    /// physical target membership before the blocking atomic commit.
    pub(crate) fn disable_outputs_scanout_batch(
        &self,
        registry: &DisplayOutputRegistry,
        outputs: &[(aurea_display::DisplayOutputId, u64)],
        validated: ValidatedScanoutDisableBatchRequest,
    ) -> io::Result<Vec<DisplayScanoutDetachedOutput>> {
        let device = self.drm_device.as_ref().ok_or_else(|| {
            io::Error::other("Session-derived DRM descriptor is unavailable")
        })?;
        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            io::Error::other("Display runtime is already borrowed")
        })?;
        runtime.disable_outputs_scanout_batch(device, registry, outputs, validated)
            .map_err(|error| io::Error::other(format!(
                "physical scanout-disable batch failed: {error}"
            )))
    }
}
