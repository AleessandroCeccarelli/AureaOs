// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns one admitted DRM device and its compositor-loop event registration.

use std::{cell::RefCell, io, os::fd::OwnedFd, rc::Rc};

use aurea_compositor::service::{CompositorSourceControl, CompositorSourceId};
use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceRuntime,
    DisplayDeviceState, DisplayNativeRoutePreparationError, DisplayPreparedKmsFramebuffer,
    DisplayPreparedKmsRouteResources, DisplayPreparedOutputResource, DisplayPreparedResources,
    DisplayPreparedResourcesError, DisplayRouteTransitionPlan, DisplayTargetRoute,
    DisplayTransitionIdentity, DisplayTransitionState, discover_display_device,
};
use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{
    GbmDeviceManager, KmsOwnedGbmScanoutFramebuffer, LinuxDrmDevice, create_event_source,
    receive_kernel_events,
};
use aurea_session::SessionDevice;

use super::super::session::SessionOwner;
use super::AdmittedDrmDevice;
use super::topology::{
    DisplayConnectorModePolicy, DisplayNativeResourcePreparationError,
    DisplayTopologyAdmissionError, DisplayTopologyObservationError, PreparedTopologyObservation,
    allocate_device_routes, project_connector_capabilities, select_device_mode_choices,
};

type DesktopDisplayRuntime =
    DisplayDeviceRuntime<DisplayPreparedKmsRouteResources, KmsOwnedGbmScanoutFramebuffer>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionDeviceCloseState {
    Pending,
    Returned,
    Unresolved,
}

/// Desktop composition owner for one Session-admitted DRM device.
///
/// The Calloop source, the descriptor used by the KMS wrapper, and the original
/// Session token have deliberately distinct ownership. The source is removed
/// first; the KMS descriptor duplicate is then dropped; only then is the
/// original Session registration returned to Session.
pub(crate) struct DisplayDeviceOwner {
    candidate_path: std::path::PathBuf,
    identity: DrmDeviceIdentity,
    runtime: Rc<RefCell<DesktopDisplayRuntime>>,
    drm_device: Option<LinuxDrmDevice<OwnedFd>>,
    gbm: Option<GbmDeviceManager>,
    session_device: Option<SessionDevice>,
    source_id: Option<CompositorSourceId>,
    session_close: SessionDeviceCloseState,
}

impl DisplayDeviceOwner {
    /// Activates Display and registers the DRM event stream on the existing
    /// compositor loop. No device node is opened here: the descriptor comes
    /// exclusively from the prior Session admission.
    pub(crate) fn register<State: 'static>(
        admitted: AdmittedDrmDevice,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> io::Result<Self> {
        let (candidate, identity, session_device) = admitted.into_parts();
        let candidate_path = candidate.path().to_path_buf();
        let descriptor = match session_device.try_clone_fd() {
            Ok(descriptor) => descriptor,
            Err(error) => {
                return close_rejected_session_device(
                    session,
                    candidate_path,
                    session_device,
                    error,
                );
            }
        };

        let drm_device = match LinuxDrmDevice::try_from_session_descriptor(descriptor, identity) {
            Ok(device) => device,
            Err(error) => {
                return close_rejected_session_device(
                    session,
                    candidate_path,
                    session_device,
                    io::Error::other(format!(
                        "Session DRM descriptor identity validation failed: {error}"
                    )),
                );
            }
        };
        let mut display_runtime = DesktopDisplayRuntime::new(identity);
        if let Err(error) = display_runtime.activate_after_session_open() {
            drop(drm_device);
            return close_rejected_session_device(
                session,
                candidate_path,
                session_device,
                io::Error::other(format!("unable to activate Display device: {error}")),
            );
        }

        // GBM receives its own duplicate from the already admitted DRM
        // descriptor. It never opens the card node or acquires Session access.
        let mut gbm = GbmDeviceManager::new();
        if let Err(error) = gbm.register(identity, &drm_device) {
            return rollback_active_device(
                session,
                candidate_path,
                session_device,
                drm_device,
                gbm,
                Rc::new(RefCell::new(display_runtime)),
                io::Error::other(format!("unable to initialize GBM device: {error}")),
            );
        }

        let source = match create_event_source(&drm_device) {
            Ok(source) => source,
            Err(error) => {
                return rollback_active_device(
                    session,
                    candidate_path,
                    session_device,
                    drm_device,
                    gbm,
                    Rc::new(RefCell::new(display_runtime)),
                    io::Error::other(format!("unable to create DRM event source: {error}")),
                );
            }
        };

        let runtime = Rc::new(RefCell::new(display_runtime));
        let callback_runtime = Rc::clone(&runtime);
        let source_id = match control.register_source(source, move |_readiness, descriptor, _| {
            let events = receive_kernel_events(descriptor).map_err(io::Error::other)?;
            let mut display = callback_runtime.try_borrow_mut().map_err(|_| {
                io::Error::other("Display device is already borrowed during KMS dispatch")
            })?;
            for event in events {
                display.dispatch_kms_event(event).map_err(|error| {
                    io::Error::other(format!("Display rejected DRM event: {error}"))
                })?;
            }
            Ok(calloop::PostAction::Continue)
        }) {
            Ok(source_id) => source_id,
            Err(error) => {
                return rollback_active_device(
                    session,
                    candidate_path,
                    session_device,
                    drm_device,
                    gbm,
                    runtime,
                    io::Error::other(format!("unable to register DRM event source: {error}")),
                );
            }
        };

        Ok(Self {
            candidate_path,
            identity,
            runtime,
            drm_device: Some(drm_device),
            gbm: Some(gbm),
            session_device: Some(session_device),
            source_id: Some(source_id),
            session_close: SessionDeviceCloseState::Pending,
        })
    }

    pub(crate) const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) fn state(&self) -> io::Result<DisplayDeviceState> {
        self.runtime
            .try_borrow()
            .map(|runtime| runtime.state())
            .map_err(|_| io::Error::other("Display device is borrowed"))
    }

    /// Captures a complete read-only DRM snapshot from this owner's
    /// Session-admitted descriptor and binds it to the active device
    /// generation. The runtime borrow ends before kernel discovery begins.
    pub(crate) fn discover_topology_snapshot(
        &self,
    ) -> Result<(DisplayDeviceDiscoverySnapshot, u64), DisplayTopologyObservationError> {
        let generation = {
            let runtime = self
                .runtime
                .try_borrow()
                .map_err(|_| DisplayTopologyObservationError::RuntimeBorrowed)?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } => generation,
                _ => return Err(DisplayTopologyObservationError::DeviceNotActive),
            }
        };

        let device = self
            .drm_device
            .as_ref()
            .ok_or(DisplayTopologyObservationError::MissingDrmDescriptor)?;
        let snapshot = discover_display_device(device).map_err(|source| {
            DisplayTopologyObservationError::Discovery {
                device: self.identity,
                source: io::Error::other(source.to_string()),
            }
        })?;
        if snapshot.device != self.identity {
            return Err(DisplayTopologyObservationError::SnapshotDeviceMismatch {
                expected: self.identity,
                actual: snapshot.device,
            });
        }

        Ok((snapshot, generation))
    }

    /// Runs this device's read-only discovery, applies explicit display policy
    /// inputs, and produces its complete KMS allocation result.
    pub(crate) fn prepare_topology_observation(
        &self,
        policies: &[DisplayConnectorModePolicy],
    ) -> Result<PreparedTopologyObservation, DisplayTopologyObservationError> {
        let (snapshot, generation) = self.discover_topology_snapshot()?;
        let capabilities = project_connector_capabilities(&snapshot)
            .map_err(DisplayTopologyObservationError::CapabilityProjection)?;
        let choices = select_device_mode_choices(&snapshot, generation, policies)
            .map_err(DisplayTopologyObservationError::ModeSelection)?;
        let allocation = allocate_device_routes(&snapshot, &choices)
            .map_err(DisplayTopologyObservationError::Allocation)?;
        Ok(PreparedTopologyObservation {
            snapshot,
            allocation,
            mode_choices: choices,
            capabilities,
        })
    }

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
        request: super::topology::DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<DisplayPreparedKmsFramebuffer, super::topology::DisplayScanoutPreparationError> {
        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                super::topology::DisplayScanoutPreparationError::Owner(
                    "Display runtime is already borrowed".into(),
                )
            })?;
            match runtime.state() {
                DisplayDeviceState::Active { generation } if generation == expected_generation => {}
                _ => {
                    return Err(super::topology::DisplayScanoutPreparationError::StaleModeSelection);
                }
            }
        }

        let drm = self.drm_device.as_ref().ok_or_else(|| {
            super::topology::DisplayScanoutPreparationError::Owner(
                "Session-derived DRM descriptor is unavailable".into(),
            )
        })?;
        let gbm = self.gbm.as_ref().ok_or_else(|| {
            super::topology::DisplayScanoutPreparationError::Owner(
                "GBM device is unavailable".into(),
            )
        })?;

        super::topology::prepare_scanout_framebuffer(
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
        request: super::topology::DisplayScanoutRequest,
        reserved_planes: &[aurea_drm::DrmPlaneId],
    ) -> Result<
        DisplayPreparedKmsRouteResources,
        (
            super::topology::DisplayScanoutRoutePreparationError,
            Option<DisplayPreparedKmsFramebuffer>,
            Option<aurea_kms::KmsModeBlob>,
        ),
    > {
        {
            let runtime = self.runtime.try_borrow().map_err(|_| {
                (
                    super::topology::DisplayScanoutRoutePreparationError::Transition(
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
                        super::topology::DisplayScanoutRoutePreparationError::Transition(
                            DisplayNativeResourcePreparationError::SnapshotMismatch,
                        ),
                        None,
                        None,
                    ));
                }
            }
            let record = runtime.transition_slot().active().ok_or_else(|| {
                (
                    super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::NoActiveTransition,
                    ),
                    None,
                    None,
                )
            })?;
            if record.identity() != identity {
                return Err((
                    super::topology::DisplayScanoutRoutePreparationError::Transition(
                        DisplayNativeResourcePreparationError::StaleTransition,
                    ),
                    None,
                    None,
                ));
            }
            if record.state() != DisplayTransitionState::Planned {
                return Err((
                    super::topology::DisplayScanoutRoutePreparationError::Transition(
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
                    super::topology::DisplayScanoutRoutePreparationError::Transition(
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
                    super::topology::DisplayScanoutRoutePreparationError::Scanout(error),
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
                super::topology::DisplayScanoutRoutePreparationError::Transition(error),
                Some(framebuffer),
                blob,
            )),
        }
    }

    /// Admits only a plan explicitly scoped to this exact DRM device.
    /// Runtime generation and transition-slot availability are validated by
    /// DisplayDeviceRuntime; no KMS request or resource allocation is started.
    pub(crate) fn admit_topology_transition(
        &self,
        plan: DisplayRouteTransitionPlan,
    ) -> Result<DisplayTransitionIdentity, DisplayTopologyAdmissionError> {
        if plan.device_scope() != Some(self.identity) {
            return Err(DisplayTopologyAdmissionError::WrongDeviceScope {
                expected: self.identity,
                actual: plan.device_scope(),
            });
        }

        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| DisplayTopologyAdmissionError::RuntimeBorrowed)?;
        runtime
            .begin_transition(plan)
            .map_err(DisplayTopologyAdmissionError::Runtime)
    }

    /// Prepares one route's native KMS mode blob and binds it to a caller-provided
    /// GBM/KMS framebuffer guard. The guard is returned unchanged on failure.
    /// This does not mark the transition Prepared; the complete route set must
    /// be assembled and validated before it is installed in the slot.
    pub(crate) fn prepare_native_route_resource(
        &self,
        identity: DisplayTransitionIdentity,
        snapshot: &DisplayDeviceDiscoverySnapshot,
        route: DisplayTargetRoute,
        framebuffer: DisplayPreparedKmsFramebuffer,
        selected_mode: DisplayBoundNativeMode,
    ) -> Result<
        DisplayPreparedKmsRouteResources,
        (
            DisplayNativeResourcePreparationError,
            DisplayPreparedKmsFramebuffer,
            Option<aurea_kms::KmsModeBlob>,
        ),
    > {
        if route.device != self.identity || snapshot.device != self.identity {
            return Err((
                DisplayNativeResourcePreparationError::WrongDevice,
                framebuffer,
                None,
            ));
        }
        if selected_mode.catalog().device() != self.identity
            || selected_mode.catalog().discovery_revision() != snapshot.discovery_revision()
            || selected_mode.catalog().connector() != route.connector
        {
            return Err((
                DisplayNativeResourcePreparationError::SnapshotMismatch,
                framebuffer,
                None,
            ));
        }

        let runtime = match self.runtime.try_borrow() {
            Ok(runtime) => runtime,
            Err(_) => {
                return Err((
                    DisplayNativeResourcePreparationError::RuntimeBorrowed,
                    framebuffer,
                    None,
                ));
            }
        };
        let record = match runtime.transition_slot().active() {
            Some(record) => record,
            None => {
                return Err((
                    DisplayNativeResourcePreparationError::NoActiveTransition,
                    framebuffer,
                    None,
                ));
            }
        };
        if record.identity() != identity {
            return Err((
                DisplayNativeResourcePreparationError::StaleTransition,
                framebuffer,
                None,
            ));
        }
        if record.state() != DisplayTransitionState::Planned {
            return Err((
                DisplayNativeResourcePreparationError::InvalidTransitionState,
                framebuffer,
                None,
            ));
        }
        let planned_route = record
            .plan()
            .additions
            .iter()
            .any(|item| item.route == route)
            || record
                .plan()
                .reconfigurations
                .iter()
                .any(|item| item.route == route);
        if !planned_route {
            return Err((
                DisplayNativeResourcePreparationError::RouteNotInPlan,
                framebuffer,
                None,
            ));
        }

        let device = match self.drm_device.as_ref() {
            Some(device) => device,
            None => {
                return Err((
                    DisplayNativeResourcePreparationError::MissingDrmDescriptor,
                    framebuffer,
                    None,
                ));
            }
        };
        runtime
            .prepare_native_kms_route_resources(
                identity,
                device,
                snapshot,
                route,
                framebuffer,
                selected_mode,
            )
            .map_err(|(error, framebuffer, blob)| {
                (
                    DisplayNativeResourcePreparationError::Native(error),
                    framebuffer,
                    blob,
                )
            })
    }

    /// Validates a complete route list against the active Planned transition
    /// without consuming resources or changing slot state.
    pub(crate) fn validate_native_transition_resource_routes(
        &self,
        identity: DisplayTransitionIdentity,
        routes: &[DisplayTargetRoute],
    ) -> Result<(), DisplayNativeResourcePreparationError> {
        let runtime = self
            .runtime
            .try_borrow()
            .map_err(|_| DisplayNativeResourcePreparationError::RuntimeBorrowed)?;
        let record = runtime
            .transition_slot()
            .active()
            .ok_or(DisplayNativeResourcePreparationError::NoActiveTransition)?;
        if record.identity() != identity {
            return Err(DisplayNativeResourcePreparationError::StaleTransition);
        }
        if record.state() != DisplayTransitionState::Planned {
            return Err(DisplayNativeResourcePreparationError::InvalidTransitionState);
        }
        DisplayPreparedResources::<DisplayPreparedKmsRouteResources>::validate_routes(
            record.plan(),
            routes,
        )
        .map_err(DisplayNativeResourcePreparationError::PreparedSet)
    }

    /// Installs a complete native route-resource set into the admitted slot.
    /// The platform bundle validates exact route coverage before the slot can
    /// advance from Planned to Prepared.
    pub(crate) fn install_native_transition_resources(
        &self,
        identity: DisplayTransitionIdentity,
        resources: Vec<(DisplayTargetRoute, DisplayPreparedKmsRouteResources)>,
    ) -> Result<(), DisplayNativeResourcePreparationError> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| DisplayNativeResourcePreparationError::RuntimeBorrowed)?;
        let plan = {
            let record = runtime
                .transition_slot()
                .active()
                .ok_or(DisplayNativeResourcePreparationError::NoActiveTransition)?;
            if record.identity() != identity {
                return Err(DisplayNativeResourcePreparationError::StaleTransition);
            }
            if record.state() != DisplayTransitionState::Planned {
                return Err(DisplayNativeResourcePreparationError::InvalidTransitionState);
            }
            record.plan().clone()
        };
        let resources = resources
            .into_iter()
            .map(|(route, resource)| DisplayPreparedOutputResource::new(route, resource))
            .collect();
        let prepared = DisplayPreparedResources::new(identity, &plan, resources)
            .map_err(DisplayNativeResourcePreparationError::PreparedSet)?;
        runtime
            .mark_transition_prepared(identity, prepared)
            .map_err(DisplayNativeResourcePreparationError::Runtime)
    }

    /// Rolls back a Planned/Prepared transition that has not been submitted.
    /// The returned record is dropped only after it has been detached from the slot.
    pub(crate) fn abort_unsubmitted_topology_transition(
        &self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTopologyAdmissionError> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| DisplayTopologyAdmissionError::RuntimeBorrowed)?;
        let record = runtime
            .abort_unsubmitted_transition(identity)
            .map_err(DisplayTopologyAdmissionError::Runtime)?;
        drop(record);
        Ok(())
    }

    /// Performs ordered teardown while retaining every step's progress.
    ///
    /// The method is safe to call again after a recoverable Display-side
    /// failure. A libseat close failure is terminal for this token: AureaSession
    /// consumes the handle and records an unresolved registration, so this
    /// owner records that outcome rather than pretending it can retry it.
    pub(crate) fn shutdown<State: 'static>(
        &mut self,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> io::Result<()> {
        if let Some(source_id) = self.source_id {
            control.unregister_source(source_id).map_err(|error| {
                io::Error::other(format!(
                    "unable to unregister DRM source for {}: {error}",
                    self.candidate_path.display()
                ))
            })?;
            self.source_id = None;
        }

        // A successful half of this pair is harmless to revisit: the KMS
        // coordinators validate and drain only submissions still pending.
        {
            let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
                io::Error::other("Display device is borrowed during multi-CRTC teardown")
            })?;
            if matches!(runtime.state(), DisplayDeviceState::Active { .. }) {
                runtime
                    .cancel_single_crtc_routes_after_event_stream_teardown()
                    .map_err(|error| io::Error::other(format!(
                        "unable to recover single-CRTC routes for {} after event teardown: {error}",
                        self.candidate_path.display()
                    )))?;
                runtime
                    .cancel_multi_crtc_routes_after_event_stream_teardown()
                    .map_err(|error| io::Error::other(format!(
                        "unable to recover multi-CRTC routes for {} after event teardown: {error}",
                        self.candidate_path.display()
                    )))?;
                runtime.begin_close().map_err(|error| {
                    io::Error::other(format!(
                        "Display device {} still owns resources: {error}",
                        self.identity
                    ))
                })?;
            }
        }

        // GBM must be released before the wrapper's DRM descriptor. Keep the
        // GBM manager in the owner if its registration cannot be removed.
        if let Some(mut gbm) = self.gbm.take() {
            if !gbm.remove(self.identity) {
                self.gbm = Some(gbm);
                return Err(io::Error::other(
                    "GBM device registration disappeared before Display teardown",
                ));
            }
            drop(gbm);
        }

        self.drm_device.take();

        // Descriptor release may already have completed on an earlier call.
        // In that case the lifecycle is Closed and completion must not run twice.
        let state = self
            .runtime
            .try_borrow()
            .map_err(|_| io::Error::other("Display device is borrowed while inspecting shutdown"))?
            .state();
        if matches!(state, DisplayDeviceState::Closing { .. }) {
            self.runtime
                .try_borrow_mut()
                .map_err(|_| {
                    io::Error::other("Display device is borrowed while completing shutdown")
                })?
                .complete_close_after_descriptor_closed()
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to complete Display device shutdown: {error}"
                    ))
                })?;
        } else if !matches!(state, DisplayDeviceState::Closed) {
            return Err(io::Error::other(
                "Display device remained active after descriptor teardown",
            ));
        }

        match self.session_close {
            SessionDeviceCloseState::Returned => return Ok(()),
            SessionDeviceCloseState::Unresolved => {
                return Err(io::Error::other(
                    "Session device close previously failed; AureaSession retains an unresolved registration",
                ));
            }
            SessionDeviceCloseState::Pending => {}
        }

        let session_device = self
            .session_device
            .take()
            .ok_or_else(|| io::Error::other("Display device lost its pending Session token"))?;
        match session.close_device(session_device) {
            Ok(()) => {
                self.session_close = SessionDeviceCloseState::Returned;
                Ok(())
            }
            Err(error) => {
                self.session_close = SessionDeviceCloseState::Unresolved;
                Err(io::Error::other(format!(
                    "unable to return Display device registration to Session: {error}"
                )))
            }
        }
    }
}

fn close_rejected_session_device<T>(
    session: &SessionOwner,
    path: std::path::PathBuf,
    device: SessionDevice,
    cause: io::Error,
) -> io::Result<T> {
    match session.close_device(device) {
        Ok(()) => Err(io::Error::other(format!(
            "DRM device {} setup failed: {cause}",
            path.display()
        ))),
        Err(close_error) => Err(io::Error::other(format!(
            "DRM device {} setup failed: {cause}; Session rollback failed: {close_error}",
            path.display()
        ))),
    }
}

fn rollback_active_device<T>(
    session: &SessionOwner,
    path: std::path::PathBuf,
    device: SessionDevice,
    drm_device: LinuxDrmDevice<OwnedFd>,
    gbm: GbmDeviceManager,
    runtime: Rc<RefCell<DesktopDisplayRuntime>>,
    cause: io::Error,
) -> io::Result<T> {
    let close_result = runtime
        .try_borrow_mut()
        .map_err(|_| io::Error::other("Display device is borrowed during setup rollback"))?
        .begin_close()
        .map_err(|error| {
            io::Error::other(format!(
                "Display setup rollback could not begin close: {error}"
            ))
        });
    if let Err(error) = close_result {
        return Err(io::Error::other(format!(
            "DRM device {} setup failed: {cause}; Display rollback failed: {error}; Session registration remains owned until Session shutdown",
            path.display()
        )));
    }

    drop(gbm);
    drop(drm_device);
    runtime
        .try_borrow_mut()
        .map_err(|_| io::Error::other("Display device is borrowed while completing setup rollback"))?
        .complete_close_after_descriptor_closed()
        .map_err(|error| io::Error::other(format!(
            "DRM device {} setup failed: {cause}; Display close completion failed: {error}; Session registration remains owned until Session shutdown",
            path.display()
        )))?;

    match session.close_device(device) {
        Ok(()) => Err(io::Error::other(format!(
            "DRM device {} setup failed: {cause}",
            path.display()
        ))),
        Err(close_error) => Err(io::Error::other(format!(
            "DRM device {} setup failed: {cause}; Session rollback failed: {close_error}",
            path.display()
        ))),
    }
}

impl Drop for DisplayDeviceOwner {
    fn drop(&mut self) {
        // Also preserve descriptor order on a failed teardown path. The
        // compositor runtime must already have removed this owner's source.
        self.gbm.take();
        self.drm_device.take();
    }
}
