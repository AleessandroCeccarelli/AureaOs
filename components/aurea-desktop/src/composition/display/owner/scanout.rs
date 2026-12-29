// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device scanout allocation and transition resource composition.

use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayPreparedKmsFramebuffer,
    DisplayPreparedKmsRouteResources, DisplayTargetRoute, DisplayTransitionIdentity,
    DisplayTransitionState, DisplayDeviceState,
};
use super::DisplayDeviceOwner;
use super::super::super::topology::{
    DisplayNativeResourcePreparationError, DisplayScanoutPreparationError,
    DisplayScanoutRequest, DisplayScanoutRoutePreparationError,
};

impl DisplayDeviceOwner {
    /// Prepares one route-scoped GBM/KMS scanout framebuffer from the exact
    /// discovery snapshot and native mode selection used by topology allocation.
    /// The active device generation is checked before allocation begins.
    pub(crate) fn prepare_scanout_framebuffer(
        &self,
        expected_generation: u64,
        snapshot: &DisplayDeviceDiscoverySnapshot,
        allocation: &aurea_display::DisplayDeviceKmsAllocation,
        route: DisplayTargetRoute,
        selected_mode: DisplayBoundNativeMode,
        request: super::super::topology::DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<DisplayPreparedKmsFramebuffer, super::super::topology::DisplayScanoutPreparationError> {
        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                super::super::topology::DisplayScanoutPreparationError::Owner(
                    "Display runtime is already borrowed".into(),
                )
            })?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } if generation == expected_generation => {}
                _ => {
                    return Err(super::super::topology::DisplayScanoutPreparationError::StaleModeSelection);
                }
            }
        }

        let drm = self.drm_device.as_ref().ok_or_else(|| {
            super::super::topology::DisplayScanoutPreparationError::Owner(
                "Session-derived DRM descriptor is unavailable".into(),
            )
        })?;
        let gbm = self.gbm.as_ref().ok_or_else(|| {
            super::super::topology::DisplayScanoutPreparationError::Owner(
                "GBM device is unavailable".into(),
            )
        })?;

        super::super::topology::prepare_scanout_framebuffer(
            expected_generation,
            snapshot,
            allocation,
            drm,
            gbm,
            route,
            selected_mode,
            request,
            reserved_planes,
        )
    }

    /// Prepares the complete native resource pair for one route in an
    /// already admitted Planned transition: an owned GBM/DRM scanout
    /// framebuffer plus the exact native mode blob. Every failure after
    /// framebuffer creation returns that guard to the caller.
    pub(crate) fn prepare_transition_scanout_route_resource(
        &self,
        identity: DisplayTransitionIdentity,
        expected_generation: u64,
        snapshot: &DisplayDeviceDiscoverySnapshot,
        allocation: &aurea_display::DisplayDeviceKmsAllocation,
        route: DisplayTargetRoute,
        selected_mode: DisplayBoundNativeMode,
        request: super::super::topology::DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<
        DisplayPreparedKmsRouteResources,
        (
            super::super::topology::DisplayScanoutRoutePreparationError,
            Option<DisplayPreparedKmsFramebuffer>,
            Option<aurea_kms::KmsModeBlob>,
        ),
    > {
        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                (
                    super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::RuntimeBorrowed,
                    ),
                    None,
                    None,
                )
            })?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } if generation == expected_generation => {}
                _ => {
                    return Err((
                        super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                            DisplayNativeResourcePreparationError::SnapshotMismatch,
                        ),
                        None,
                        None,
                    ));
                }
            }
            let record = runtime.transition_slot().active().ok_or_else(|| {
                (
                    super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::NoActiveTransition,
                    ),
                    None,
                    None,
                )
            })?;
            if record.identity() != identity {
                return Err((
                    super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::StaleTransition,
                    ),
                    None,
                    None,
                ));
            }
            if record.state() != DisplayTransitionState::Planned {
                return Err((
                    super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::InvalidTransitionState,
                    ),
                    None,
                    None,
                ));
            }
            let route_is_planned = record.plan().additions.iter().any(|item| item.route == route)
                || record.plan().reconfigurations.iter().any(|item| item.route == route);
            if !route_is_planned {
                return Err((
                    super::super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::RouteNotInPlan,
                    ),
                    None,
                    None,
                ));
            }
        }

        let framebuffer = self
            .prepare_scanout_framebuffer(
                expected_generation,
                snapshot,
                allocation,
                route,
                selected_mode,
                request,
                reserved_planes,
            )
            .map_err(|error| {
                (
                    super::super::topology::DisplayScanoutRoutePreparationError::Scanout(error),
                    None,
                    None,
                )
            })?;

        match self.prepare_native_route_resource(
            identity,
            snapshot,
            route,
            framebuffer,
            selected_mode,
        ) {
            Ok(resources) => Ok(resources),
            Err((error, framebuffer, blob)) => Err((
                super::super::topology::DisplayScanoutRoutePreparationError::Transition(error),
                Some(framebuffer),
                blob,
            )),
        }
    }


}
