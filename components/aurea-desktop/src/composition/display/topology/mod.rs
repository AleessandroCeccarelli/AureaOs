// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology ownership, separate from per-device resources.

mod admission;
mod batch;
mod allocation;
mod capabilities;
mod descriptor_projection;
mod discovery;
mod manager;
mod mode_selection;
mod observation;
mod policy;
mod publication;
mod resource_batch;
mod group_resource_batch;
mod scanout;
mod scanout_groups;
mod transport;

pub(crate) use admission::{
    AdmittedDisplayDeviceTransition, DisplayTopologyAdmissionBatchError,
    admit_complete_device_plans,
};
pub(crate) use allocation::{
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, allocate_device_routes,
};
pub(crate) use discovery::{
    DisplayDeviceDiscoveryStage, DisplayStageScanoutFramebufferObservation,
    DisplayDiscoveryBatchError, DisplayDiscoveryCoordinator,
    DisplayTopologyDiscoveryBatch,
};
pub(crate) use descriptor_projection::{
    DisplayDescriptorProjection, DisplayDescriptorProjectionError,
    UnpublishedDisplayConnector, project_display_descriptors,
};
pub(crate) use capabilities::{
    DisplayCapabilityProjectionError, DisplayConnectorCapabilitySnapshot,
    project_connector_capabilities,
};
pub(crate) use batch::{
    DisplayTopologyBatchError, DisplayTopologyCollectionError,
    DisplayTopologyGpuLifecycleError, DisplayTopologyObservationBatch,
};
pub(crate) use manager::{DisplayTopologyDevicePlans, DisplayTopologyOwner};
pub(crate) use mode_selection::{
    DisplayConnectorModePolicy, DisplayDeviceModeSelectionError, select_device_mode_choices,
};
pub(crate) use publication::{
    DisplayTopologyPublicationCommit, DisplayTopologyPublicationError,
    publish_complete_topology_additions,
};
pub(crate) use policy::{
    DisplayConnectorDeferredPolicy, DisplayConnectorDisableIntent,
    DisplayConnectorPolicyDecision, DisplayConnectorPolicyEvidence,
    DisplayConnectorPolicyState, DisplayPolicyProvider, DisplayPolicyProviderError,
    DisplayTopologyPolicyBatch, DisplayTopologyPolicyCoordinator,
    DisplayTopologyPolicyDecision, DisplayTopologyPolicyError,
    DisplayTopologyDisableOwnerPreflight, DisplayTopologyDisableOwnerPreflightError,
    DisplayTopologyDisableDeviceOutcome, DisplayTopologyDisableExecutionReport,
    DisplayTopologyDisableResolutionBatch, DisplayTopologyDisableResolutionError,
    DisplayTopologyPolicyExecutionBatch,
};
pub(crate) use observation::{
    DisplayNativeResourcePreparationError, DisplayTopologyAdmissionError,
    DisplayTopologyObservationError, PreparedTopologyObservation,
};

pub(crate) use resource_batch::{
    DisplayTopologyResourceBatchError, install_complete_device_resources,
};
pub(crate) use group_resource_batch::{
    DisplayTopologyGroupResourceBatchError, install_complete_device_scanout_groups,
};
pub(crate) use transport::{
    DisplayDrmTypecConnectorJoin, DisplayDrmTypecConnectorJoinState,
    DisplayDrmUsb4PortJoin, DisplayTypecUsb4PortJoinState,
    DisplayTransportTopologyObservation,
};

pub(crate) use scanout_groups::DisplayScanoutGroupCoordinator;

pub(crate) use scanout::{
    DisplayScanoutPreparationError, DisplayScanoutRequest, DisplayScanoutRoutePreparationError,
    prepare_scanout_framebuffer,
};
