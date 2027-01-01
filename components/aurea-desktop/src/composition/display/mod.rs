// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-mediated admission of native Display devices.

mod admission;
mod gpu_policy;
mod hotplug;
mod multi_device_admission;
mod owner;
mod owner_reconciliation;
mod ownership;
mod topology;
mod worker_lifecycle;

pub(crate) use admission::{AdmittedDrmDevice, admit_drm_candidate};
pub(crate) use gpu_policy::{
    DisplayGpuAdmissionSelection, DisplayGpuHardwareEvidence, DisplayGpuHardwareEvidenceManager,
    DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation, DisplayGpuPolicyError,
    DisplayGpuPolicyManager, DisplayGpuRole, DisplayGpuRoleAssignment, DisplayGpuRolePolicy,
    DisplayGpuThunderboltEvidence, DisplayGpuThunderboltEvidenceManager,
    DisplayGpuThunderboltState, DisplayGpuTransportDisposition, DisplayGpuTransportLifecycleChange,
    DisplayGpuTransportLifecycleEntry, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleManager, DisplayGpuTransportLifecycleState,
    DisplayGpuTransportPolicyDecision, DisplayGpuTransportPolicyManager,
};
pub(crate) use hotplug::DrmHotplugOwner;
pub(crate) use multi_device_admission::{
    DisplayDeviceAdmissionPlan, DisplayGpuAdmissionPlanError, DisplayMultiDeviceAdmissionError,
    DisplayMultiDeviceAdmissionManager, DisplayMultiDeviceAdmissionOutcome,
};
pub(crate) use owner::DisplayDeviceOwner;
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
    DisplayConnectorCapabilitySnapshot, DisplayConnectorModeChoice, DisplayConnectorModePolicy,
    DisplayConnectorPolicyDecision, DisplayConnectorPolicyState, DisplayDescriptorProjection,
    DisplayDescriptorProjectionError, DisplayDeviceAllocationError,
    DisplayDeviceModeSelectionError, DisplayNativeResourcePreparationError, DisplayPolicyProvider,
    DisplayPolicyProviderError, DisplayScanoutGroupCoordinator, DisplayTopologyAdmissionBatchError,
    DisplayTopologyAdmissionError, DisplayTopologyBatchError, DisplayTopologyCollectionError,
    DisplayTopologyDevicePlans, DisplayTopologyGpuLifecycleError,
    DisplayTopologyGroupResourceBatchError, DisplayTopologyObservationBatch,
    DisplayTopologyObservationError, DisplayTopologyOwner, DisplayTopologyPublicationCommit,
    DisplayTopologyPublicationError, DisplayTopologyResourceBatchError,
    UnpublishedDisplayConnector, admit_complete_device_plans, allocate_device_routes,
    install_complete_device_resources, install_complete_device_scanout_groups,
    project_connector_capabilities, project_display_descriptors,
    publish_complete_topology_additions, select_device_mode_choices,
};
pub(crate) use worker_lifecycle::{DisplayWorkerLifecycleManager, DisplayWorkerLifecycleState};
