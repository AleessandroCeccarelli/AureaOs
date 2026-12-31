// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology registry and immutable planning boundary.

use std::collections::HashSet;

use aurea_display::{
    DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation, DisplayOutputRegistry,
    DisplayPreferencesSnapshot,
    DisplayRouteTransitionError, DisplayRouteTransitionPlan, DisplayTopologyInput,
    DisplayTopologyObservation,
};
use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardInventory;
use super::discovery::{DisplayDiscoveryBatchError, DisplayDiscoveryCoordinator, DisplayTopologyDiscoveryBatch};
use super::policy::{
    DisplayConnectorPolicyEvidence, DisplayTopologyPolicyBatch,
    DisplayTopologyPolicyCoordinator, DisplayTopologyPolicyError,
    DisplayTopologyDisableResolutionBatch, DisplayTopologyDisableResolutionError,
    DisplayTopologyPolicyExecutionBatch,
};
use super::batch::{
    DisplayTopologyBatchError, DisplayTopologyCollectionError, DisplayTopologyObservationBatch,
};

use super::super::DisplayDeviceOwner;
use super::allocation::DisplayConnectorModeChoice;
use super::capabilities::DisplayConnectorCapabilitySnapshot;
use super::mode_selection::DisplayConnectorModePolicy;
use super::observation::DisplayTopologyObservationError;
use super::transport::{
    DisplayTransportTopologyManager, DisplayTransportTopologyManagerError,
};

/// Immutable global plan and its exact per-device partitions.
///
/// The device list is copied from the complete observation batch; each local
/// plan is derived from the same registry revision and global plan.
pub(crate) struct DisplayTopologyDevicePlans {
    pub(crate) global: DisplayRouteTransitionPlan,
    pub(crate) devices: Vec<(DrmDeviceIdentity, DisplayRouteTransitionPlan)>,
    /// Exact immutable input from which the global and scoped plans were derived.
    pub(crate) source_input: DisplayTopologyInput,
    /// Registry revision against which the immutable route diff was prepared.
    pub(crate) source_registry_revision: u64,
}

/// Composition-owned coordinator shared by every admitted Display device.
///
/// This owner contains only global logical topology state. DRM descriptors,
/// Session tokens, GBM/KMS managers, event sources and transition slots remain
/// in their respective per-device owners.
pub(crate) struct DisplayTopologyOwner {
    registry: DisplayOutputRegistry,
    transport_manager: DisplayTransportTopologyManager,
}

impl DisplayTopologyOwner {
    /// Prepares an explicit multi-device admission order from one complete
    /// seat inventory. Secondary GPUs are never selected implicitly; callers
    /// must supply their exact identities from a higher-level policy decision.
    /// This method is side-effect-free and does not open Session descriptors.
    pub(crate) fn prepare_device_admission_plan(
        inventory: &DrmCardInventory,
        requested_secondary: &[DrmDeviceIdentity],
    ) -> Result<
        super::super::multi_device_admission::DisplayDeviceAdmissionPlan,
        super::super::multi_device_admission::DisplayMultiDeviceAdmissionError,
    > {
        super::super::multi_device_admission::DisplayMultiDeviceAdmissionManager::prepare(
            inventory,
            requested_secondary,
        )
    }

    /// Prepares a complete reconciliation between the current seat inventory,
    /// explicit desired secondary devices and the worker-retained owner set.
    /// No device is opened, shut down or removed from the registry here.
    pub(crate) fn prepare_owner_reconciliation(
        inventory: &DrmCardInventory,
        requested_secondary: &[DrmDeviceIdentity],
        registry: &super::super::ownership::DisplayDeviceOwnerRegistry,
    ) -> Result<
        super::super::owner_reconciliation::DisplayOwnerReconciliationPlan,
        super::super::owner_reconciliation::DisplayOwnerReconciliationError,
    > {
        super::super::owner_reconciliation::DisplayOwnerReconciliationManager::prepare(
            inventory,
            requested_secondary,
            registry,
        )
    }

    /// Executes the teardown phase of a reconciliation. Published outputs
    /// are physically disabled and retired before their device owners are
    /// shut down. Admission remains a separate subsequent phase.
    pub(crate) fn execute_owner_reconciliation_teardown<State: 'static>(
        plan: &super::super::owner_reconciliation::DisplayOwnerReconciliationPlan,
        owners: &mut super::super::ownership::DisplayDeviceOwnerRegistry,
        topology: &mut Self,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
    ) -> super::super::owner_reconciliation::DisplayOwnerReconciliationOutcome {
        super::super::owner_reconciliation::DisplayOwnerReconciliationExecutor::execute_teardown(
            plan, owners, topology, control, session,
        )
    }

    /// Retries only detached-resource retirement captured by a previous
    /// teardown report. Completed physical disable groups are not replayed.
    pub(crate) fn retry_owner_reconciliation_teardown<State: 'static>(
        plan: &super::super::owner_reconciliation::DisplayOwnerReconciliationPlan,
        owners: &mut super::super::ownership::DisplayDeviceOwnerRegistry,
        topology: &mut Self,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
        previous: super::super::owner_reconciliation::DisplayOwnerReconciliationOutcome,
    ) -> super::super::owner_reconciliation::DisplayOwnerReconciliationOutcome {
        super::super::owner_reconciliation::DisplayOwnerReconciliationExecutor::retry_pending_teardown(
            plan, owners, topology, control, session, previous,
        )
    }

    /// Executes the admission phase of a reconciliation. Any outstanding
    /// teardown identity blocks admission before a Session device is opened.
    pub(crate) fn execute_owner_reconciliation_admission<State: 'static>(
        plan: &super::super::owner_reconciliation::DisplayOwnerReconciliationPlan,
        owners: &mut super::super::ownership::DisplayDeviceOwnerRegistry,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
    ) -> super::super::owner_reconciliation::DisplayOwnerReconciliationOutcome {
        super::super::owner_reconciliation::DisplayOwnerReconciliationExecutor::execute_admission(
            plan, owners, control, session,
        )
    }

    /// Executes one explicit multi-device admission plan. If a candidate
    /// fails, earlier owners are shut down in reverse order; owners whose
    /// teardown fails remain in the returned outcome and must be retained.
    /// This does not publish logical outputs or make hardware transactions
    /// across devices atomic.
    pub(crate) fn execute_device_admission_plan<State: 'static>(
        plan: &super::super::multi_device_admission::DisplayDeviceAdmissionPlan,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
    ) -> super::super::multi_device_admission::DisplayMultiDeviceAdmissionOutcome {
        super::super::multi_device_admission::DisplayMultiDeviceAdmissionManager::execute(
            plan, control, session,
        )
    }

    /// Creates the one registry for the compositor worker lifetime.
    pub(crate) fn new() -> Self {
        Self {
            registry: DisplayOutputRegistry::new(),
            transport_manager: DisplayTransportTopologyManager::new(),
        }
    }

    /// Borrows the global registry for read-only identity resolution/planning.
    pub(crate) fn registry(&self) -> &DisplayOutputRegistry {
        &self.registry
    }

    /// Returns an owned, deterministic snapshot of the logical outputs
    /// currently assigned to one physical Display owner. The snapshot carries
    /// only output identities and generations; it does not transfer KMS,
    /// framebuffer, mode-blob, descriptor or Session ownership.
    pub(crate) fn outputs_for_device(
        &self,
        device: DrmDeviceIdentity,
    ) -> Vec<aurea_display::DisplayOutput> {
        let mut outputs = self
            .registry
            .iter()
            .filter(|output| output.device() == device)
            .cloned()
            .collect::<Vec<_>>();
        outputs.sort_by_key(|output| output.id());
        outputs
    }

    /// Grants one exclusive mutation window to the composition transaction
    /// that publishes or retires outputs through their owning device runtime.
    pub(crate) fn registry_mut(&mut self) -> &mut DisplayOutputRegistry {
        &mut self.registry
    }

    /// Joins discovery and KMS allocation results only when every active
    /// device has one complete snapshot. The platform adapter additionally
    /// requires exactly one allocation result per snapshot, including an
    /// explicit empty result for a device with no assigned routes.
    pub(crate) fn assemble_complete_input(
        snapshots: &[DisplayDeviceDiscoverySnapshot],
        allocations: &[DisplayDeviceKmsAllocation],
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayTopologyInput, DisplayTopologyBatchError> {
        let mut expected = HashSet::with_capacity(active_devices.len());
        for device in active_devices {
            if !expected.insert(*device) {
                return Err(DisplayTopologyBatchError::DuplicateActiveDevice(*device));
            }
        }

        let input = DisplayTopologyObservation::from_discovery_allocations(snapshots, allocations)
            .map_err(DisplayTopologyBatchError::Input)?;

        let observed = input
            .observation
            .observed_devices
            .iter()
            .copied()
            .collect::<HashSet<_>>();

        if let Some(device) = expected.difference(&observed).next() {
            return Err(DisplayTopologyBatchError::MissingActiveSnapshot(*device));
        }
        if let Some(device) = observed.difference(&expected).next() {
            return Err(DisplayTopologyBatchError::SnapshotForInactiveDevice(
                *device,
            ));
        }

        Ok(input)
    }

    /// Validates a complete borrowed set of active per-device owners and
    /// captures each exact active generation. This does not transfer ownership,
    /// open Session descriptors, or mutate any Display device.
    pub(crate) fn collect_active_owner_set<'a>(
        owners: &[&'a DisplayDeviceOwner],
    ) -> Result<
        super::super::ownership::DisplayActiveOwnerSet<'a>,
        super::super::ownership::DisplayOwnerCollectionError,
    > {
        super::super::ownership::DisplayOwnerCollectionManager::collect(owners)
    }

    /// Captures the complete active-device discovery inventory without
    /// selecting modes or allocating KMS resources. The owner set is validated
    /// for unique identity and active generation before discovery begins.
    pub(crate) fn collect_discovery_batch(
        owners: &[&DisplayDeviceOwner],
    ) -> Result<DisplayTopologyDiscoveryBatch, DisplayDiscoveryBatchError> {
        let owner_set = Self::collect_active_owner_set(owners)
            .map_err(|error| DisplayDiscoveryBatchError::OwnerCollection(format!("{error:?}")))?;
        let validated_owners = owner_set.owners();
        let batch = DisplayDiscoveryCoordinator::collect_complete_batch(&validated_owners)?;

        // Owner state is sampled before discovery. Bind every resulting stage
        // back to that exact generation so a close/reopen race cannot enter a
        // global batch under stale ownership evidence.
        for (entry, (identity, stage)) in owner_set.entries.iter().zip(&batch.stages) {
            if entry.identity != *identity {
                return Err(DisplayDiscoveryBatchError::OwnerCollection(
                    "validated owner order differs from discovery batch order".to_owned(),
                ));
            }
            if entry.generation != stage.generation {
                return Err(DisplayDiscoveryBatchError::GenerationChanged {
                    identity: entry.identity,
                    expected: entry.generation,
                    actual: stage.generation,
                });
            }
        }

        Ok(batch)
    }

    /// Resolves one persisted preference snapshot across the exact complete
    /// discovery batch. Evidence must explicitly cover every discovered
    /// connector and is matched by device, connector and discovery revision.
    /// No mode selection or KMS allocation is performed here.
    pub(crate) fn resolve_discovery_policy(
        discovery: &DisplayTopologyDiscoveryBatch,
        saved: &DisplayPreferencesSnapshot,
        evidence: &[DisplayConnectorPolicyEvidence],
    ) -> Result<DisplayTopologyPolicyBatch, DisplayTopologyPolicyError> {
        DisplayTopologyPolicyCoordinator::resolve(discovery, saved, evidence)
    }

    /// Partitions a complete policy batch into mode-selection inputs,
    /// explicit disable intents, and decisions that require further work.
    /// No scanout is disabled and no KMS route is allocated by this method.
    pub(crate) fn partition_policy_execution(
        batch: DisplayTopologyPolicyBatch,
    ) -> DisplayTopologyPolicyExecutionBatch {
        DisplayTopologyPolicyExecutionBatch::from_policy_batch(batch)
    }

    /// Preflights the complete set of device owners required by a resolved
    /// multi-device disable batch. This must succeed before callers begin any
    /// physical transaction; duplicate or missing owners are rejected without
    /// touching scanout or the output registry.
    pub(crate) fn preflight_disable_resolution_owners(
        resolution: &DisplayTopologyDisableResolutionBatch,
        owners: &[&DisplayDeviceOwner],
    ) -> Result<
        super::policy::DisplayTopologyDisableOwnerPreflight,
        super::policy::DisplayTopologyDisableOwnerPreflightError,
    > {
        super::policy::DisplayTopologyDisableOwnerPreflight::resolve(resolution, owners)
    }

    /// Executes every resolved device group after one complete owner
    /// preflight. Each device transaction is independent: failures are
    /// recorded and do not erase successful outcomes from earlier devices.
    /// The source registry revision is checked once before the first physical
    /// operation; subsequent groups use their exact output IDs and generations
    /// because successful retirements necessarily advance the registry revision.
    pub(crate) fn execute_disable_resolution_batch(
        &mut self,
        owners: &[&DisplayDeviceOwner],
        resolution: &DisplayTopologyDisableResolutionBatch,
    ) -> std::io::Result<super::policy::DisplayTopologyDisableExecutionReport> {
        let actual_revision = self.registry.revision();
        if actual_revision != resolution.source_registry_revision {
            return Err(std::io::Error::other(format!(
                "Display disable resolution is stale: registry revision changed from {} to {}",
                resolution.source_registry_revision,
                actual_revision
            )));
        }

        let preflight = Self::preflight_disable_resolution_owners(resolution, owners)
            .map_err(|error| {
                std::io::Error::other(format!(
                    "Display disable owner preflight failed: {error:?}"
                ))
            })?;
        let mut outcomes = Vec::with_capacity(preflight.owners_by_device.len());

        for (device, owner_index) in preflight.owners_by_device {
            let Some(owner) = owners.get(owner_index) else {
                return Err(std::io::Error::other(format!(
                    "Display disable owner preflight returned an invalid index for {device}"
                )));
            };
            let Some((_, outputs)) = resolution
                .outputs_by_device
                .iter()
                .find(|(candidate, _)| *candidate == device)
            else {
                return Err(std::io::Error::other(format!(
                    "Display disable resolution lost the preflighted group for {device}"
                )));
            };

            let outcome = match owner.disable_and_retire_published_outputs_classified(
                &mut self.registry,
                outputs,
            ) {
                super::super::owner::DisplayDeviceScanoutDisableOutcome::Completed {
                    retired_outputs,
                } => super::policy::DisplayTopologyDisableDeviceOutcome::Completed {
                    retired_outputs,
                },
                super::super::owner::DisplayDeviceScanoutDisableOutcome::RetirementPending {
                    outputs,
                    error,
                } => super::policy::DisplayTopologyDisableDeviceOutcome::RetirementPending {
                    outputs,
                    error,
                },
                super::super::owner::DisplayDeviceScanoutDisableOutcome::Failed { error } => {
                    super::policy::DisplayTopologyDisableDeviceOutcome::Failed { error }
                }
            };
            outcomes.push((device, outcome));
        }

        Ok(super::policy::DisplayTopologyDisableExecutionReport {
            outcomes,
            already_unpublished: resolution.already_unpublished.len(),
        })
    }

    /// Retries only resource retirement for devices whose previous report
    /// proves physical detach already succeeded. It never submits another KMS
    /// disable transaction for those outputs.
    pub(crate) fn retry_disable_resolution_retirements(
        &mut self,
        owners: &[&DisplayDeviceOwner],
        previous: super::policy::DisplayTopologyDisableExecutionReport,
    ) -> std::io::Result<super::policy::DisplayTopologyDisableExecutionReport> {
        let mut owners_by_device = std::collections::HashMap::with_capacity(owners.len());
        for owner in owners {
            if owners_by_device.insert(owner.identity(), *owner).is_some() {
                return Err(std::io::Error::other(format!(
                    "duplicate Display owner supplied during retirement retry: {}",
                    owner.identity()
                )));
            }
        }

        let mut outcomes = Vec::with_capacity(previous.outcomes.len());
        for (device, outcome) in previous.outcomes {
            let next = match outcome {
                super::policy::DisplayTopologyDisableDeviceOutcome::RetirementPending {
                    outputs,
                    ..
                } => {
                    let Some(owner) = owners_by_device.get(&device).copied() else {
                        outcomes.push((
                            device,
                            super::policy::DisplayTopologyDisableDeviceOutcome::RetirementPending {
                                outputs,
                                error: "matching Display owner is unavailable for retirement retry".to_owned(),
                            },
                        ));
                        continue;
                    };
                    match owner.retry_detached_scanout_outputs_retirement(
                        &mut self.registry,
                        &outputs,
                    ) {
                        Ok(retired) => {
                            super::policy::DisplayTopologyDisableDeviceOutcome::Completed {
                                retired_outputs: retired.len(),
                            }
                        }
                        Err(error) => {
                            super::policy::DisplayTopologyDisableDeviceOutcome::RetirementPending {
                                outputs,
                                error: error.to_string(),
                            }
                        }
                    }
                }
                other => other,
            };
            outcomes.push((device, next));
        }

        Ok(super::policy::DisplayTopologyDisableExecutionReport {
            outcomes,
            already_unpublished: previous.already_unpublished,
        })
    }

    /// Executes the resolved disable set belonging to one exact device
    /// owner. The owner's physical transaction and ordered retirement path
    /// remain the only execution boundary; other device groups are untouched.
    pub(crate) fn execute_disable_resolution_for_device(
        &mut self,
        owner: &DisplayDeviceOwner,
        resolution: &DisplayTopologyDisableResolutionBatch,
    ) -> std::io::Result<Vec<aurea_display::DisplayRetiredOutput>> {
        let actual_revision = self.registry.revision();
        if actual_revision != resolution.source_registry_revision {
            return Err(std::io::Error::other(format!(
                "Display disable resolution is stale: registry revision changed from {} to {}",
                resolution.source_registry_revision,
                actual_revision
            )));
        }
        let device = owner.identity();
        let Some((_, outputs)) = resolution
            .outputs_by_device
            .iter()
            .find(|(candidate, _)| *candidate == device)
        else {
            return Ok(Vec::new());
        };
        if outputs.is_empty() {
            return Ok(Vec::new());
        }
        owner.disable_and_retire_published_outputs(&mut self.registry, outputs)
    }

    /// Resolves explicit disable intents to the exact currently published
    /// output generations. Unpublished connectors are reported separately;
    /// this method performs no physical detach or registry mutation.
    pub(crate) fn resolve_disable_intents(
        &self,
        intents: &[super::policy::DisplayConnectorDisableIntent],
        owners: &[&DisplayDeviceOwner],
    ) -> Result<DisplayTopologyDisableResolutionBatch, DisplayTopologyDisableResolutionError> {
        DisplayTopologyDisableResolutionBatch::resolve(&self.registry, intents, owners)
    }

    /// Collects one complete per-device snapshot/allocation pair from
    /// every active owner. The supplied policy slice is explicit per device;
    /// no settings or capability defaults are fabricated here.
    pub(crate) fn collect_complete_input(
        &mut self,
        owners: &[(&DisplayDeviceOwner, &[DisplayConnectorModePolicy])],
    ) -> Result<DisplayTopologyObservationBatch, DisplayTopologyCollectionError> {
        let mut active_devices = Vec::with_capacity(owners.len());
        let mut snapshots = Vec::with_capacity(owners.len());
        let mut allocations = Vec::with_capacity(owners.len());
        let mut capabilities = Vec::new();
        let mut mode_choices = Vec::new();

        for (owner, policies) in owners {
            let identity = owner.identity();
            if active_devices.contains(&identity) {
                return Err(DisplayTopologyCollectionError::DuplicateActiveDevice(
                    identity,
                ));
            }
            active_devices.push(identity);

            let observation = owner
                .prepare_topology_observation(policies)
                .map_err(|error| DisplayTopologyCollectionError::DeviceDiscovery {
                    device: identity,
                    source: error,
                })?;
            snapshots.push(observation.snapshot);
            allocations.push(observation.allocation);
            mode_choices.extend(observation.mode_choices);
            capabilities.extend(observation.capabilities);
        }

        let input = Self::assemble_complete_input(&snapshots, &allocations, &active_devices)
            .map_err(DisplayTopologyCollectionError::Batch)?;
        let transport_batch = self
            .transport_manager
            .observe(&snapshots)
            .map_err(|error| match error {
                DisplayTransportTopologyManagerError::RevisionExhausted => {
                    DisplayTopologyCollectionError::TransportObservationRevisionExhausted
                }
                DisplayTransportTopologyManagerError::Tracker(error) => {
                    DisplayTopologyCollectionError::TransportTracker(error)
                }
            })?;
        let drm_typec_connector_joins = transport_batch.drm_typec_connector_joins;
        let drm_usb4_port_joins = transport_batch.drm_usb4_port_joins;
        let transports = transport_batch.observation;
        active_devices.sort_unstable();
        // Attach logical identity only for outputs already published by the
        // global registry. Newly discovered connectors deliberately remain
        // unresolved until their output-registration transaction commits.
        for capability in &mut capabilities {
            capability.published_output = self
                .registry
                .active_identity_for_connector(capability.device, capability.connector);
        }
        Ok(DisplayTopologyObservationBatch {
            input,
            active_devices,
            capabilities,
            mode_choices,
            drm_typec_connector_joins,
            drm_usb4_port_joins,
            transports,
        })
    }

    /// Prepares one immutable global diff from a complete, validated input.
    /// Callers must not invoke this with a partial active-device collection.
    pub(crate) fn prepare_plan(
        &self,
        input: &DisplayTopologyInput,
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        DisplayRouteTransitionPlan::prepare(&self.registry, input, active_devices)
    }

    /// Prepares a plan using the exact active-device set captured with the
    /// complete observation batch. Callers cannot accidentally omit an active
    /// device or substitute a different set between collection and planning.
    pub(crate) fn prepare_complete_plan(
        &self,
        batch: &DisplayTopologyObservationBatch,
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        self.prepare_plan(&batch.input, &batch.active_devices)
    }

    /// Prepares the global diff and partitions it for every device captured
    /// by the complete batch. No per-device transition slot is mutated here.
    pub(crate) fn prepare_complete_device_plans(
        &self,
        batch: &DisplayTopologyObservationBatch,
    ) -> Result<DisplayTopologyDevicePlans, DisplayRouteTransitionError> {
        let global = self.prepare_complete_plan(batch)?;
        let mut devices = Vec::with_capacity(batch.active_devices.len());
        for device in &batch.active_devices {
            let scoped = self.plan_for_device(&global, *device)?;
            devices.push((*device, scoped));
        }
        Ok(DisplayTopologyDevicePlans {
            global,
            devices,
            source_input: batch.input.clone(),
            source_registry_revision: self.registry.revision(),
        })
    }

    /// Derives the only plan a per-device transition owner may receive.
    pub(crate) fn plan_for_device(
        &self,
        plan: &DisplayRouteTransitionPlan,
        device: DrmDeviceIdentity,
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        plan.for_device(&self.registry, device)
    }
}
