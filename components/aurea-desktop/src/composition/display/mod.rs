// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-mediated admission of native Display devices.

mod admission;
mod owner;
mod topology;

pub(crate) use admission::{AdmittedDrmDevice, admit_drm_candidate};
pub(crate) use owner::DisplayDeviceOwner;
pub(crate) use topology::{
    AdmittedDisplayDeviceTransition, DisplayTopologyAdmissionBatchError, admit_complete_device_plans,
    DisplayCapabilityProjectionError, DisplayConnectorCapabilitySnapshot,
    project_connector_capabilities,
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, DisplayTopologyBatchError, DisplayTopologyDevicePlans,
    DisplayTopologyOwner, DisplayTopologyObservationBatch, DisplayConnectorModePolicy, DisplayDeviceModeSelectionError, DisplayTopologyCollectionError,
    DisplayNativeResourcePreparationError, DisplayTopologyAdmissionError, DisplayTopologyObservationError,
    select_device_mode_choices, allocate_device_routes,
    DisplayTopologyResourceBatchError, install_complete_device_resources,
};
