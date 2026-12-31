// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-mediated admission of native Display devices.

mod admission;
mod hotplug;
mod gpu_policy;
mod owner;
mod ownership;
mod owner_reconciliation;
mod multi_device_admission;
mod topology;
mod worker_lifecycle;

pub(crate) use admission::{AdmittedDrmDevice, admit_drm_candidate};
pub(crate) use hotplug::DrmHotplugOwner;
pub(crate) use gpu_policy::{
    DisplayGpuAdmissionSelection, DisplayGpuHardwareEvidence, DisplayGpuHardwareEvidenceManager,
    DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation,
    DisplayGpuPolicyError, DisplayGpuPolicyManager,
    DisplayGpuThunderboltEvidence, DisplayGpuThunderboltEvidenceManager,
    DisplayGpuThunderboltState, DisplayGpuTransportLifecycleChange,
    DisplayGpuTransportLifecycleEntry, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleManager,
    DisplayGpuTransportLifecycleState, DisplayGpuTransportDisposition,
    DisplayGpuTransportPolicyDecision, DisplayGpuTransportPolicyManager,
    DisplayGpuRole, DisplayGpuRoleAssignment, DisplayGpuRolePolicy,
};
pub(crate) use owner::DisplayDeviceOwner;
pub(crate) use worker_lifecycle::{DisplayWorkerLifecycleManager, DisplayWorkerLifecycleState};
pub(crate) use multi_device_admission::{
    DisplayDeviceAdmissionPlan, DisplayGpuAdmissionPlanError, DisplayMultiDeviceAdmissionError,
    DisplayMultiDeviceAdmissionManager, DisplayMultiDeviceAdmissionOutcome,
};
pub(crate) use owner_reconciliation::{
    DisplayOwnerReconciliationError, DisplayOwnerReconciliationManager,
    DisplayOwnerReconciliationOutcome, DisplayOwnerReconciliationPlan,
    DisplayOwnerReconciliationRecovery,
};
pub(crate) use ownership::{
    DisplayActiveOwnerSet, DisplayDeviceOwnerRegistry, DisplayOwnerCollectionError,
    DisplayOwnerCollectionManager, DisplayOwnerRegistryDuplicate, DisplayOwnerRegistryManager,
};
pub(crate) use topology::{
    AdmittedDisplayDeviceTransition, DisplayCapabilityProjectionError,
    DisplayDescriptorProjection, DisplayDescriptorProjectionError, UnpublishedDisplayConnector,
    DisplayConnectorCapabilitySnapshot, DisplayConnectorModeChoice, DisplayConnectorModePolicy,
    DisplayConnectorPolicyDecision, DisplayConnectorPolicyState, DisplayPolicyProvider,
    DisplayPolicyProviderError,
    DisplayDeviceAllocationError, DisplayDeviceModeSelectionError,
    DisplayNativeResourcePreparationError, DisplayTopologyAdmissionBatchError,
    DisplayTopologyGpuLifecycleError,
    DisplayTopologyAdmissionError, DisplayTopologyBatchError, DisplayTopologyCollectionError,
    DisplayTopologyDevicePlans, DisplayTopologyObservationBatch, DisplayTopologyObservationError,
    DisplayTopologyGroupResourceBatchError, DisplayTopologyOwner,
    DisplayTopologyPublicationCommit, DisplayTopologyPublicationError,
    DisplayTopologyResourceBatchError, DisplayScanoutGroupCoordinator,
    admit_complete_device_plans,
    allocate_device_routes, install_complete_device_resources,
    install_complete_device_scanout_groups, publish_complete_topology_additions,
    project_connector_capabilities,
    project_display_descriptors,
    select_device_mode_choices,
};
