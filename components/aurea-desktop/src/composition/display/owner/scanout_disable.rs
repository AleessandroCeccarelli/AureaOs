// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped physical scanout-disable preparation and submission.

use aurea_display::{DisplayOutputId, DisplayOutputRegistry, DisplayScanoutDetachedOutput};
use aurea_kms::{
    DrmScanoutStateSnapshot, KmsScanoutDisableObjects, ValidatedScanoutDisableBatchRequest,
    build_scanout_disable_batch_plan, build_scanout_disable_batch_plan_for_crtcs,
    scan_physical_scanout_state, validate_scanout_disable_batch_plan,
};

use super::DisplayDeviceOwner;
use std::io;

/// Classified result of one device-owned disable transaction. A retirement
/// failure is distinct from a disable failure because scanout is already
/// detached and must never be disabled a second time.
pub(crate) enum DisplayDeviceScanoutDisableOutcome {
    Completed {
        retired_outputs: usize,
    },
    RetirementPending {
        outputs: Vec<(DisplayOutputId, u64)>,
        error: String,
    },
    Failed {
        error: String,
    },
}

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
            let runtime = self
                .runtime
                .try_borrow()
                .map_err(|_| io::Error::other("Display runtime is already borrowed"))?;
            match runtime.state() {
                aurea_display::DisplayDeviceState::Active { generation } => generation,
                _ => return Err(io::Error::other("Display device is not active")),
            }
        };
        let device = self
            .drm_device
            .as_ref()
            .ok_or_else(|| io::Error::other("Session-derived DRM descriptor is unavailable"))?;
        let snapshot: DrmScanoutStateSnapshot = scan_physical_scanout_state(device, generation)
            .map_err(|error| {
                io::Error::other(format!(
                    "unable to capture physical DRM scanout state: {error}"
                ))
            })?;
        if snapshot.device_identity() != self.identity {
            return Err(io::Error::other(
                "physical scanout snapshot belongs to another DRM device",
            ));
        }
        let plan = build_scanout_disable_batch_plan(&snapshot, objects).map_err(|error| {
            io::Error::other(format!(
                "unable to prepare physical scanout-disable batch: {error}"
            ))
        })?;
        validate_scanout_disable_batch_plan(device, &plan).map_err(|error| {
            io::Error::other(format!(
                "physical scanout-disable TEST_ONLY validation failed: {error}"
            ))
        })
    }

    /// Prepares a complete device-wide detach for an exact set of published
    /// Display output generations. Connector and plane handles are derived
    /// from the same physical KMS snapshot; callers never supply guessed planes.
    pub(crate) fn prepare_published_scanout_disable_batch(
        &self,
        registry: &DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
    ) -> io::Result<ValidatedScanoutDisableBatchRequest> {
        if outputs.is_empty() {
            return Err(io::Error::other(
                "published scanout disable selection is empty",
            ));
        }
        let mut selected = std::collections::HashSet::with_capacity(outputs.len());
        let mut crtcs = Vec::with_capacity(outputs.len());
        for (id, generation) in outputs {
            if !selected.insert(*id) {
                return Err(io::Error::other(format!(
                    "duplicate Display output {} in scanout disable selection",
                    id.raw()
                )));
            }
            let output = registry.get(*id).ok_or_else(|| {
                io::Error::other(format!("Display output {} is not published", id.raw()))
            })?;
            if output.device() != self.identity || output.generation() != *generation {
                return Err(io::Error::other(format!(
                    "Display output {} device or generation does not match the active owner",
                    id.raw()
                )));
            }
            if !crtcs.contains(&output.crtc()) {
                crtcs.push(output.crtc());
            }
        }
        crtcs.sort_unstable();

        let generation = {
            let runtime = self
                .runtime
                .try_borrow()
                .map_err(|_| io::Error::other("Display runtime is already borrowed"))?;
            match runtime.state() {
                aurea_display::DisplayDeviceState::Active { generation } => generation,
                _ => return Err(io::Error::other("Display device is not active")),
            }
        };
        let device = self
            .drm_device
            .as_ref()
            .ok_or_else(|| io::Error::other("Session-derived DRM descriptor is unavailable"))?;
        let snapshot = scan_physical_scanout_state(device, generation).map_err(|error| {
            io::Error::other(format!(
                "unable to capture physical DRM scanout state: {error}"
            ))
        })?;
        if snapshot.device_identity() != self.identity {
            return Err(io::Error::other(
                "physical scanout snapshot belongs to another DRM device",
            ));
        }
        let plan =
            build_scanout_disable_batch_plan_for_crtcs(&snapshot, &crtcs).map_err(|error| {
                io::Error::other(format!(
                    "unable to derive complete physical scanout-disable batch: {error}"
                ))
            })?;
        validate_scanout_disable_batch_plan(device, &plan).map_err(|error| {
            io::Error::other(format!(
                "physical scanout-disable TEST_ONLY validation failed: {error}"
            ))
        })
    }

    /// Executes one exact published-output disable transaction and then
    /// retires the detached resources in Display's required order.
    ///
    /// Preparation captures fresh physical scanout state and performs KMS
    /// TEST_ONLY validation. Submission revalidates the output generations
    /// and complete target membership in the runtime. Logical output
    /// retirement is attempted only after physical detach evidence exists.
    /// If resource retirement fails, Display retains the exact obligations
    /// for the existing retry path.
    pub(crate) fn disable_and_retire_published_outputs(
        &self,
        registry: &mut DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
    ) -> io::Result<Vec<aurea_display::DisplayRetiredOutput>> {
        let validated = self.prepare_published_scanout_disable_batch(registry, outputs)?;
        let detached = self.disable_outputs_scanout_batch(registry, outputs, validated)?;
        self.retire_detached_scanout_outputs(registry, detached)
    }

    /// Executes one device disable and classifies post-detach retirement
    /// failures separately so callers can retry retirement without replaying
    /// the physical atomic disable.
    pub(crate) fn disable_and_retire_published_outputs_classified(
        &self,
        registry: &mut DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
    ) -> DisplayDeviceScanoutDisableOutcome {
        let validated = match self.prepare_published_scanout_disable_batch(registry, outputs) {
            Ok(validated) => validated,
            Err(error) => {
                return DisplayDeviceScanoutDisableOutcome::Failed {
                    error: error.to_string(),
                };
            }
        };
        let detached = match self.disable_outputs_scanout_batch(registry, outputs, validated) {
            Ok(detached) => detached,
            Err(error) => {
                return DisplayDeviceScanoutDisableOutcome::Failed {
                    error: error.to_string(),
                };
            }
        };
        match self.retire_detached_scanout_outputs(registry, detached) {
            Ok(retired) => DisplayDeviceScanoutDisableOutcome::Completed {
                retired_outputs: retired.len(),
            },
            Err(error) => DisplayDeviceScanoutDisableOutcome::RetirementPending {
                outputs: outputs.to_vec(),
                error: error.to_string(),
            },
        }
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
        let device = self
            .drm_device
            .as_ref()
            .ok_or_else(|| io::Error::other("Session-derived DRM descriptor is unavailable"))?;
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Display runtime is already borrowed"))?;
        runtime
            .disable_outputs_scanout_batch(device, registry, outputs, validated)
            .map_err(|error| {
                io::Error::other(format!("physical scanout-disable batch failed: {error}"))
            })
    }
}
