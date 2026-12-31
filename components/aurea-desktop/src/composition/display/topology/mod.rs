// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology ownership, separate from per-device resources.

mod admission;
mod allocation;
mod capabilities;
mod manager;
mod mode_selection;
mod observation;
mod resource_batch;
mod group_resource_batch;
mod scanout;
mod transport;

pub(crate) use admission::{
    AdmittedDisplayDeviceTransition, DisplayTopologyAdmissionBatchError,
    admit_complete_device_plans,
};
pub(crate) use allocation::{
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, allocate_device_routes,
};
pub(crate) use capabilities::{
    DisplayCapabilityProjectionError, DisplayConnectorCapabilitySnapshot,
    project_connector_capabilities,
};
pub(crate) use manager::{
    DisplayTopologyBatchError, DisplayTopologyCollectionError, DisplayTopologyDevicePlans,
    DisplayTopologyObservationBatch, DisplayTopologyOwner,
};
pub(crate) use mode_selection::{
    DisplayConnectorModePolicy, DisplayDeviceModeSelectionError, select_device_mode_choices,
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

pub(crate) use transport::DisplayTransportTopologyObservation;

pub(crate) use scanout::{
    DisplayScanoutPreparationError, DisplayScanoutRequest, DisplayScanoutRoutePreparationError,
    prepare_scanout_framebuffer,
};
