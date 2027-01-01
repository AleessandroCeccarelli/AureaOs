// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns one admitted DRM device and its compositor-loop event registration.

use std::{cell::RefCell, io, os::fd::OwnedFd, rc::Rc};

use aurea_compositor::service::{CompositorSourceControl, CompositorSourceId};
use aurea_display::{
    DisplayBoundNativeMode, DisplayDeviceDiscoverySnapshot, DisplayDeviceRuntime,
    DisplayDeviceState, DisplayOutput, DisplayOutputRegistry, DisplayPreparedKmsFramebuffer,
    DisplayPreparedKmsRouteResources, DisplayTopologyInput, DisplayTopologyPlan,
    DisplayPreparedOutputResource, DisplayPreparedResources, DisplayPreparedResourcesError,
    DisplayRouteTransitionPlan, DisplayTargetRoute, DisplayTransitionIdentity,
    DisplayTransitionState, discover_display_device,
};
use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{
    DrmDeviceResource, GbmDeviceManager, KmsEventReadError, KmsOwnedGbmScanoutFramebuffer,
    KmsPageFlipDispatch, LinuxDrmDevice, create_event_source, receive_kernel_events,
};
use aurea_session::SessionDevice;

use super::super::session::SessionOwner;
use super::AdmittedDrmDevice;
use super::topology::{
    DisplayConnectorModePolicy, DisplayDeviceDiscoveryStage, DisplayDiscoveryCoordinator,
    DisplayNativeResourcePreparationError,
    DisplayStageScanoutFramebufferObservation, DisplayTopologyAdmissionError,
    DisplayTopologyObservationError, PreparedTopologyObservation,
    allocate_device_routes, select_device_mode_choices,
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
    gbm_lease_active: bool,
    event_source_lease_active: bool,
    session_close: SessionDeviceCloseState,
}

mod scanout;
mod scanout_disable;
pub(crate) use scanout_disable::DisplayDeviceScanoutDisableOutcome;
mod scanout_retirement;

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

        // Admit both dependent-resource leases before publishing the Calloop
        // source. Once registration succeeds, no fallible setup operation may
        // remain between the source and the fully constructed owner.
        let lease_admission = runtime
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Display runtime is borrowed during source lease admission"))
            .and_then(|mut display| {
                display
                    .acquire_device_resource(DrmDeviceResource::GbmAllocator)
                    .map_err(|error| io::Error::other(format!("unable to admit GBM lifecycle lease: {error}")))?;
                if let Err(error) =
                    display.acquire_device_resource(DrmDeviceResource::EventNotifier)
                {
                    let rollback = display.release_device_resource(DrmDeviceResource::GbmAllocator);
                    return Err(io::Error::other(format!(
                        "unable to admit DRM event-source lifecycle lease: {error}; GBM lease rollback: {:?}",
                        rollback.err()
                    )));
                }
                Ok(())
            });
        if let Err(error) = lease_admission {
            return rollback_active_device(
                session,
                candidate_path,
                session_device,
                drm_device,
                gbm,
                runtime,
                error,
            );
        }

        let callback_runtime = Rc::clone(&runtime);
        let source_id = match control.register_source(source, move |_readiness, descriptor, _| {
            let events = receive_kernel_events(descriptor).map_err(|error| match error {
                KmsEventReadError::DeviceUnavailable { .. } | KmsEventReadError::EndOfFile => {
                    io::Error::new(
                        io::ErrorKind::NotConnected,
                        format!("DRM device event stream was lost: {error}"),
                    )
                }
                other => io::Error::other(other),
            })?;
            let mut display = callback_runtime.try_borrow_mut().map_err(|_| {
                io::Error::other("Display device is already borrowed during KMS dispatch")
            })?;
            for event in events {
                let dispatch = display.dispatch_kms_event(event).map_err(|error| {
                    io::Error::other(format!("Display rejected DRM event: {error}"))
                })?;
                match dispatch {
                    Some(KmsPageFlipDispatch::SingleCrtc(completion, presentation)) => {
                        display
                            .retire_completed_kms_framebuffer(completion, presentation)
                            .map_err(|error| {
                                io::Error::other(format!(
                                    "Display failed to retire completed KMS framebuffer: {error}"
                                ))
                            })?;
                    }
                    Some(KmsPageFlipDispatch::MultiCrtc(progress, presentation)) => {
                        display
                            .retire_completed_kms_framebuffer(
                                progress.completion,
                                presentation,
                            )
                            .map_err(|error| {
                                io::Error::other(format!(
                                    "Display failed to retire completed multi-CRTC framebuffer: {error}"
                                ))
                            })?;
                    }
                    None => {}
                }
            }
            Ok(calloop::PostAction::Continue)
        }) {
            Ok(source_id) => source_id,
            Err(error) => {
                let lease_rollback = runtime
                    .try_borrow_mut()
                    .map_err(|_| {
                        io::Error::other(
                            "Display runtime is borrowed during source-registration rollback",
                        )
                    })
                    .and_then(|mut display| {
                        // These leases represent independent acquisitions. A
                        // failure to reconcile one must never suppress the
                        // release attempt for the other.
                        let event_result = display
                            .release_device_resource(DrmDeviceResource::EventNotifier)
                            .map_err(|error| {
                                format!("event-source lease rollback failed: {error}")
                            });
                        let gbm_result = display
                            .release_device_resource(DrmDeviceResource::GbmAllocator)
                            .map_err(|error| format!("GBM lease rollback failed: {error}"));

                        let failures = [event_result, gbm_result]
                            .into_iter()
                            .filter_map(Result::err)
                            .collect::<Vec<_>>();
                        if failures.is_empty() {
                            Ok(())
                        } else {
                            Err(io::Error::other(failures.join("; ")))
                        }
                    });
                let cause = match lease_rollback {
                    Ok(()) => io::Error::other(format!("unable to register DRM event source: {error}")),
                    Err(rollback) => io::Error::other(format!(
                        "unable to register DRM event source: {error}; lifecycle lease rollback failed: {rollback}"
                    )),
                };
                return rollback_active_device(
                    session,
                    candidate_path,
                    session_device,
                    drm_device,
                    gbm,
                    runtime,
                    cause,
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
            gbm_lease_active: true,
            event_source_lease_active: true,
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
        let snapshot = discover_display_device(device, generation).map_err(|source| {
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

    /// Captures one immutable discovery stage: DRM snapshot, active generation
    /// and capability projection all retain the same discovery provenance.
    pub(crate) fn discover_topology_stage(
        &self,
    ) -> Result<DisplayDeviceDiscoveryStage, DisplayTopologyObservationError> {
        let (snapshot, generation) = self.discover_topology_snapshot()?;
        DisplayDiscoveryCoordinator::project(snapshot, generation)
            .map_err(DisplayTopologyObservationError::CapabilityProjection)
    }

    /// Correlates the physical scanout state from this exact discovery stage
    /// with this owner's retained framebuffer guards. No second DRM scan is
    /// performed; the stage's topology validation and active generation are
    /// required before the ownership join is attempted.
    pub(crate) fn observe_stage_scanout_framebuffer_ownership(
        &self,
        stage: &DisplayDeviceDiscoveryStage,
    ) -> Result<DisplayStageScanoutFramebufferObservation, DisplayTopologyObservationError> {
        if stage.snapshot.device != self.identity {
            return Err(DisplayTopologyObservationError::SnapshotDeviceMismatch {
                expected: self.identity,
                actual: stage.snapshot.device,
            });
        }

        stage
            .snapshot
            .scanout_topology
            .as_ref()
            .map_err(|error| {
                DisplayTopologyObservationError::ScanoutTopologyUnavailable(error.to_string())
            })?;

        let scanout_state = stage
            .snapshot
            .scanout_state
            .as_ref()
            .map_err(|error| {
                DisplayTopologyObservationError::ScanoutStateUnavailable(error.to_string())
            })?;

        let runtime = self
            .runtime
            .try_borrow()
            .map_err(|_| DisplayTopologyObservationError::RuntimeBorrowed)?;
        match runtime.state() {
            DisplayDeviceState::Active { generation } if generation == stage.generation => {}
            DisplayDeviceState::Active { generation: actual } => {
                return Err(DisplayTopologyObservationError::StaleDeviceGeneration {
                    expected: stage.generation,
                    actual,
                });
            }
            _ => return Err(DisplayTopologyObservationError::DeviceNotActive),
        }

        let observation = runtime
            .observe_scanout_framebuffer_ownership(scanout_state)
            .map_err(DisplayTopologyObservationError::FramebufferOwnership)?;
        Ok(DisplayStageScanoutFramebufferObservation::new(
            stage.snapshot.discovery_revision(),
            observation,
        ))
    }

    /// Consumes a previously captured stage. The exact snapshot is reused for
    /// mode selection and KMS allocation; no second discovery or projection is
    /// performed. A stale device generation is rejected before planning.
    pub(crate) fn prepare_topology_observation_from_stage(
        &self,
        stage: DisplayDeviceDiscoveryStage,
        policies: &[DisplayConnectorModePolicy],
    ) -> Result<PreparedTopologyObservation, DisplayTopologyObservationError> {
        if stage.snapshot.device != self.identity {
            return Err(DisplayTopologyObservationError::SnapshotDeviceMismatch {
                expected: self.identity,
                actual: stage.snapshot.device,
            });
        }
        {
            let runtime = self
                .runtime
                .try_borrow()
                .map_err(|_| DisplayTopologyObservationError::RuntimeBorrowed)?;
            match runtime.state() {
                DisplayDeviceState::Active { generation: current }
                    if current == stage.generation => {}
                DisplayDeviceState::Active { generation: actual } => {
                    return Err(DisplayTopologyObservationError::StaleDeviceGeneration {
                        expected: stage.generation,
                        actual,
                    });
                }
                _ => return Err(DisplayTopologyObservationError::DeviceNotActive),
            }
        }

        let choices = select_device_mode_choices(&stage.snapshot, stage.generation, policies)
            .map_err(DisplayTopologyObservationError::ModeSelection)?;
        let allocation = allocate_device_routes(&stage.snapshot, &choices)
            .map_err(DisplayTopologyObservationError::Allocation)?;
        Ok(PreparedTopologyObservation {
            snapshot: stage.snapshot,
            allocation,
            mode_choices: choices,
            capabilities: stage.capabilities,
        })
    }

    /// Compatibility entry point for callers that already supply policies.
    /// New policy orchestration should retain and pass the discovery stage.
    pub(crate) fn prepare_topology_observation_from_snapshot(
        &self,
        snapshot: DisplayDeviceDiscoverySnapshot,
        generation: u64,
        policies: &[DisplayConnectorModePolicy],
    ) -> Result<PreparedTopologyObservation, DisplayTopologyObservationError> {
        let stage = DisplayDiscoveryCoordinator::project(snapshot, generation)
            .map_err(DisplayTopologyObservationError::CapabilityProjection)?;
        self.prepare_topology_observation_from_stage(stage, policies)
    }

    /// Captures one discovery snapshot and delegates all downstream work to
    /// the snapshot-bound path. Policy providers can use the same path after
    /// resolving preferences against this exact snapshot.
    pub(crate) fn prepare_topology_observation(
        &self,
        policies: &[DisplayConnectorModePolicy],
    ) -> Result<PreparedTopologyObservation, DisplayTopologyObservationError> {
        let (snapshot, generation) = self.discover_topology_snapshot()?;
        self.prepare_topology_observation_from_snapshot(snapshot, generation, policies)
    }

    /// Publishes only the new-output portion of a complete global topology
    /// plan through this device's existing Display/KMS registration transaction.
    ///
    /// The caller must hold the composition-wide topology mutation window and
    /// pass the same input/plan pair that was prepared from the complete active
    /// device inventory. This method does not perform modesets or activate
    /// scanout; it only commits logical output identities and KMS registrations.
    pub(crate) fn publish_topology_additions(
        &self,
        registry: &mut DisplayOutputRegistry,
        topology: &DisplayTopologyInput,
        plan: &aurea_display::DisplayRouteTransitionPlan,
    ) -> io::Result<Vec<DisplayOutput>> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| io::Error::other("Display runtime is already borrowed during output publication"))?;
        runtime
            .register_transition_additions_batch(registry, topology, plan)
            .map_err(|error| io::Error::other(format!(
                "Display output publication failed for device {}: {error}",
                self.identity
            )))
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

    /// Derives the group-aware transition from the exact active route plan
    /// and the per-device membership registry. The registry borrow never
    /// escapes the runtime RefCell; the returned transition is an owned value.
    pub(crate) fn prepare_native_transition_scanout_groups(
        &self,
        identity: DisplayTransitionIdentity,
    ) -> Result<
        aurea_display::DisplayScanoutGroupTransition,
        DisplayNativeResourcePreparationError,
    > {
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
        let registry = runtime
            .scanout_group_registry()
            .ok_or(DisplayNativeResourcePreparationError::ScanoutGroupRegistryUnavailable)?;
        super::topology::DisplayScanoutGroupCoordinator::prepare(
            identity,
            record.plan(),
            registry,
        )
        .map_err(DisplayNativeResourcePreparationError::ScanoutGroupTransition)
    }

    /// Checks that a complete group-aware bundle matches the exact active
    /// Planned transition before any device slot in a worker batch is mutated.
    pub(crate) fn validate_native_transition_scanout_groups(
        &self,
        identity: DisplayTransitionIdentity,
        prepared: &aurea_display::DisplayPreparedKmsScanoutTransition,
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
        if !prepared.matches_plan(identity, record.plan()) {
            return Err(DisplayNativeResourcePreparationError::GroupTransitionPlanMismatch);
        }
        Ok(())
    }

    /// Installs the complete group-aware physical scanout bundle after its
    /// target membership and prepared resource set have been validated by
    /// aurea-display. The route-centric prepared slot is never touched.
    pub(crate) fn install_native_transition_scanout_groups(
        &self,
        identity: DisplayTransitionIdentity,
        prepared: aurea_display::DisplayPreparedKmsScanoutTransition,
    ) -> Result<(), DisplayNativeResourcePreparationError> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| DisplayNativeResourcePreparationError::RuntimeBorrowed)?;
        runtime
            .mark_transition_group_scanout_prepared(identity, prepared)
            .map_err(DisplayNativeResourcePreparationError::Runtime)
    }

    /// Commits the complete group-aware resource bundle after topology
    /// publication. The runtime remains the sole owner of KMS registry,
    /// framebuffer, mode-blob and recovery mutations.
    pub(crate) fn commit_published_scanout_groups(
        &self,
        outputs: &DisplayOutputRegistry,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), aurea_display::DisplayPublishedScanoutGroupTransactionError> {
        let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
            aurea_display::DisplayPublishedScanoutGroupTransactionError::RuntimeBorrowed
        })?;
        runtime.commit_published_scanout_groups(outputs, identity)
    }

    /// Rolls back a Planned/Prepared transition that has not been submitted.
    /// The Display runtime retains the record until every prepared KMS resource
    /// has been explicitly destroyed or remains available for a later retry.
    pub(crate) fn abort_unsubmitted_topology_transition(
        &self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTopologyAdmissionError> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| DisplayTopologyAdmissionError::RuntimeBorrowed)?;
        runtime
            .abort_unsubmitted_transition(identity)
            .map_err(DisplayTopologyAdmissionError::Runtime)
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
        if self.event_source_lease_active {
            self.runtime
                .try_borrow_mut()
                .map_err(|_| {
                    io::Error::other(
                        "Display runtime is borrowed while releasing DRM event-source lease",
                    )
                })?
                .release_device_resource(DrmDeviceResource::EventNotifier)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to release DRM event-source lifecycle lease: {error}"
                    ))
                })?;
            self.event_source_lease_active = false;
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
            }
        }

        // Normal page-flip retirement may have retained a framebuffer guard
        // after an explicit DRM destroy failure. The event source is already
        // unregistered and KMS pending routes have been recovered above, so
        // retry those exact completed-frame obligations before device close.
        // Destroy retries and post-destroy lease retries are separate: never
        // repeat an irreversible framebuffer destroy after it already worked.
        {
            let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
                io::Error::other(
                    "Display device is borrowed while retrying completed framebuffer retirement",
                )
            })?;
            runtime
                .retry_completed_kms_framebuffer_retirements()
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retry completed KMS framebuffer retirement for {}: {error}",
                        self.candidate_path.display()
                    ))
                })?;
            runtime
                .retry_completed_kms_framebuffer_lease_releases()
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retry completed KMS framebuffer lease release for {}: {error}",
                        self.candidate_path.display()
                    ))
                })?;
        }

        // Published-resource recovery owns guards and any framebuffer lease
        // debt left by an unsuccessful publication rollback. It must drain before
        // prepared-transition retirement, GBM teardown, or device close.
        {
            let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
                io::Error::other(
                    "Display device is borrowed while retrying published-resource recovery",
                )
            })?;
            runtime
                .retry_published_resource_recovery()
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to recover published KMS resources for {}: {error}",
                        self.candidate_path.display()
                    ))
                })?;
        }

        // Aborted, never-submitted transitions still own concrete prepared
        // framebuffer and mode-blob guards. Retire them before GBM and device
        // teardown; failed destroys remain in Display for the next shutdown retry.
        {
            let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
                io::Error::other(
                    "Display device is borrowed while retrying aborted prepared-resource retirement",
                )
            })?;
            runtime
                .retry_aborted_prepared_kms_resources()
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to retire aborted prepared KMS resources for {}: {error}",
                        self.candidate_path.display()
                    ))
                })?;
        }

        // GBM is a dependent owner: destroy its concrete registration first,
        // then release its lifecycle lease. On failure both owner and lease
        // remain retained for an exact retry.
        if let Some(mut gbm) = self.gbm.take() {
            if !gbm.remove(self.identity) {
                self.gbm = Some(gbm);
                return Err(io::Error::other(
                    "GBM device registration disappeared before Display teardown",
                ));
            }
            drop(gbm);
        }
        if self.gbm_lease_active {
            self.runtime
                .try_borrow_mut()
                .map_err(|_| {
                    io::Error::other("Display runtime is borrowed while releasing GBM lease")
                })?
                .release_device_resource(DrmDeviceResource::GbmAllocator)
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to release GBM lifecycle lease after GBM teardown: {error}"
                    ))
                })?;
            self.gbm_lease_active = false;
        }

        // Only after dependent GBM teardown and lease release may Display
        // enter Removing. The descriptor remains alive until this succeeds.
        {
            let mut runtime = self.runtime.try_borrow_mut().map_err(|_| {
                io::Error::other("Display device is borrowed before close admission")
            })?;
            if matches!(runtime.state(), DisplayDeviceState::Active { .. }) {
                runtime.begin_close().map_err(|error| {
                    io::Error::other(format!(
                        "Display device {} still owns resources: {error}",
                        self.identity
                    ))
                })?;
            }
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
