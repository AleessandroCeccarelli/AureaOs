// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device scanout allocation and transition resource composition.

use super::super::topology::{
    DisplayNativeResourcePreparationError, DisplayScanoutPreparationError, DisplayScanoutRequest,
    DisplayScanoutRoutePreparationError,
};
use super::DisplayDeviceOwner;
use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceState,
    DisplayPreparedKmsFramebuffer, DisplayPreparedKmsRouteResources,
    DisplayPreparedKmsScanoutGroup, DisplayScanoutGroupMembership, DisplayTargetRoute,
    DisplayTransitionIdentity, DisplayTransitionState,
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
        request: DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<DisplayPreparedKmsFramebuffer, DisplayScanoutPreparationError> {
        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                DisplayScanoutPreparationError::Owner("Display runtime is already borrowed".into())
            })?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } if generation == expected_generation => {}
                _ => {
                    return Err(DisplayScanoutPreparationError::StaleModeSelection);
                }
            }
        }

        let drm = self.drm_device.as_ref().ok_or_else(|| {
            DisplayScanoutPreparationError::Owner(
                "Session-derived DRM descriptor is unavailable".into(),
            )
        })?;
        let gbm = self.gbm.as_ref().ok_or_else(|| {
            DisplayScanoutPreparationError::Owner("GBM device is unavailable".into())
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

    /// Prepares one physical scanout owner for a complete clone group.
    ///
    /// The caller supplies the exact logical membership and one native mode
    /// choice per member. The framebuffer allocator is invoked once, using a
    /// representative route only after every route has been proven to share
    /// the same CRTC and native timing. KMS then validates all selections and
    /// creates one shared mode blob.
    pub(crate) fn prepare_transition_scanout_group(
        &self,
        identity: DisplayTransitionIdentity,
        expected_generation: u64,
        snapshot: &DisplayDeviceDiscoverySnapshot,
        allocation: &aurea_display::DisplayDeviceKmsAllocation,
        membership: DisplayScanoutGroupMembership,
        members: &[(DisplayTargetRoute, DisplayBoundNativeMode)],
        request: DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<
        DisplayPreparedKmsScanoutGroup,
        (
            DisplayScanoutGroupPreparationError,
            Option<DisplayPreparedKmsFramebuffer>,
            Option<aurea_kms::KmsValidatedModeBlobGroup>,
        ),
    > {
        let group = membership.group();
        if identity.device() != self.identity
            || identity.device_generation() != expected_generation
            || snapshot.device != self.identity
            || group.device() != self.identity
            || group.device_generation() != expected_generation
            || membership.transition() != identity
        {
            return Err((DisplayScanoutGroupPreparationError::IdentityMismatch, None, None));
        }
        if members.len() != membership.member_count() || members.is_empty() {
            return Err((DisplayScanoutGroupPreparationError::MemberCoverageMismatch, None, None));
        }

        let mut seen = std::collections::HashSet::with_capacity(members.len());
        let mut selections = Vec::with_capacity(members.len());
        let mut representative = None;
        for (route, mode) in members {
            let catalog = mode.catalog();
            if route.device != self.identity
                || route.crtc != group.crtc()
                || route.mode != membership.mode()
                || route.clone_group != membership.clone_group()
                || catalog.device() != self.identity
                || catalog.device_generation() != expected_generation
                || catalog.discovery_revision() != snapshot.discovery_revision()
                || catalog.connector() != route.connector
                || mode.native_timing() != route.mode.native_timing().ok_or(
                    DisplayScanoutGroupPreparationError::NativeTimingMismatch,
                )?
                || !membership.members().iter().any(|member| member.connector() == route.connector)
                || !seen.insert(route.connector)
            {
                return Err((DisplayScanoutGroupPreparationError::MemberCoverageMismatch, None, None));
            }
            if representative.is_none() {
                representative = Some((*route, *mode));
            }
            selections.push(mode.kms_selection());
        }
        if seen.len() != membership.member_count()
            || membership.members().iter().any(|member| !seen.contains(&member.connector()))
        {
            return Err((DisplayScanoutGroupPreparationError::MemberCoverageMismatch, None, None));
        }

        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                (DisplayScanoutGroupPreparationError::RuntimeBorrowed, None, None)
            })?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } if generation == expected_generation => {}
                _ => return Err((DisplayScanoutGroupPreparationError::StaleGeneration, None, None)),
            }
            let record = runtime.transition_slot().active().ok_or((
                DisplayScanoutGroupPreparationError::NoActiveTransition,
                None,
                None,
            ))?;
            if record.identity() != identity {
                return Err((DisplayScanoutGroupPreparationError::StaleTransition, None, None));
            }
            if record.state() != DisplayTransitionState::Planned {
                return Err((DisplayScanoutGroupPreparationError::InvalidTransitionState, None, None));
            }
            // The physical owner must cover the complete target group, not
            // merely a subset of the routes that require logical replacement.
            // Existing clone members can be unchanged while another member is
            // added or reconfigured, so they are part of the same physical
            // scanout preparation even though they are absent from the changed
            // route lists.
            let planned_group_routes = record
                .plan()
                .unchanged
                .iter()
                .map(|item| item.route)
                .chain(record.plan().additions.iter().map(|item| item.route))
                .chain(record.plan().reconfigurations.iter().map(|item| item.route))
                .filter(|route| {
                    route.device == group.device()
                        && route.crtc == group.crtc()
                        && route.mode == membership.mode()
                        && route.clone_group == membership.clone_group()
                })
                .collect::<std::collections::HashSet<_>>();
            let supplied_group_routes = members
                .iter()
                .map(|(route, _)| *route)
                .collect::<std::collections::HashSet<_>>();
            if supplied_group_routes.len() != members.len()
                || supplied_group_routes != planned_group_routes
            {
                return Err((DisplayScanoutGroupPreparationError::RouteNotInPlan, None, None));
            }
        }

        let (route, mode) = representative.expect("non-empty member set was validated");
        let framebuffer = self.prepare_scanout_framebuffer(
            expected_generation, snapshot, allocation, route, mode, request, reserved_planes,
        ).map_err(|error| (DisplayScanoutGroupPreparationError::Scanout(error), None, None))?;

        let runtime = match self.runtime.try_borrow() {
            Ok(runtime) => runtime,
            Err(_) => {
                return Err((
                    DisplayScanoutGroupPreparationError::RuntimeBorrowed,
                    Some(framebuffer),
                    None,
                ));
            }
        };
        let device = match self.drm_device.as_ref() {
            Some(device) => device,
            None => {
                return Err((
                    DisplayScanoutGroupPreparationError::MissingDrmDescriptor,
                    Some(framebuffer),
                    None,
                ));
            }
        };
        let mode_blob_group = match runtime.create_native_mode_blob_group(device, &selections, snapshot) {
            Ok(group) => group,
            Err(error) => {
                return Err((
                    DisplayScanoutGroupPreparationError::Kms(error),
                    Some(framebuffer),
                    None,
                ));
            }
        };
        drop(runtime);

        DisplayPreparedKmsScanoutGroup::new(identity, membership, framebuffer, mode_blob_group, &selections)
            .map_err(|(error, framebuffer, blob_group)| (
                DisplayScanoutGroupPreparationError::PreparedGroup(error),
                Some(framebuffer),
                Some(blob_group),
            ))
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
        request: DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<
        DisplayPreparedKmsRouteResources,
        (
            DisplayScanoutRoutePreparationError,
            Option<DisplayPreparedKmsFramebuffer>,
            Option<aurea_kms::KmsModeBlob>,
        ),
    > {
        if identity.device() != self.identity
            || snapshot.device != self.identity
            || route.device != self.identity
        {
            return Err((
                DisplayScanoutRoutePreparationError::Transition(
                    DisplayNativeResourcePreparationError::WrongDevice,
                ),
                None,
                None,
            ));
        }
        if identity.device_generation() != expected_generation {
            return Err((
                DisplayScanoutRoutePreparationError::Transition(
                    DisplayNativeResourcePreparationError::StaleDeviceGeneration,
                ),
                None,
                None,
            ));
        }

        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                (
                    DisplayScanoutRoutePreparationError::Transition(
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
                        DisplayScanoutRoutePreparationError::Transition(
                            DisplayNativeResourcePreparationError::StaleDeviceGeneration,
                        ),
                        None,
                        None,
                    ));
                }
            }
            let record = runtime.transition_slot().active().ok_or_else(|| {
                (
                    DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::NoActiveTransition,
                    ),
                    None,
                    None,
                )
            })?;
            if record.identity() != identity {
                return Err((
                    DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::StaleTransition,
                    ),
                    None,
                    None,
                ));
            }
            if record.state() != DisplayTransitionState::Planned {
                return Err((
                    DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::InvalidTransitionState,
                    ),
                    None,
                    None,
                ));
            }
            let route_is_planned = record
                .plan()
                .additions
                .iter()
                .any(|item| item.route == route)
                || record
                    .plan()
                    .reconfigurations
                    .iter()
                    .any(|item| item.route == route);
            if !route_is_planned {
                return Err((
                    DisplayScanoutRoutePreparationError::Transition(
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
                    DisplayScanoutRoutePreparationError::Scanout(error),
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
                DisplayScanoutRoutePreparationError::Transition(error),
                Some(framebuffer),
                blob,
            )),
        }
    }
}

/// Why one complete physical clone-group resource could not be prepared.
#[derive(Debug)]
pub(crate) enum DisplayScanoutGroupPreparationError {
    IdentityMismatch,
    MemberCoverageMismatch,
    NativeTimingMismatch,
    RuntimeBorrowed,
    StaleGeneration,
    NoActiveTransition,
    StaleTransition,
    InvalidTransitionState,
    RouteNotInPlan,
    MissingDrmDescriptor,
    Scanout(DisplayScanoutPreparationError),
    Kms(aurea_display::DisplayDeviceError),
    PreparedGroup(aurea_display::DisplayPreparedKmsScanoutGroupError),
}

impl std::fmt::Display for DisplayScanoutGroupPreparationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "physical clone-group scanout preparation failed: {self:?}")
    }
}

impl std::error::Error for DisplayScanoutGroupPreparationError {}
