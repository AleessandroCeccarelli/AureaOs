// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology ownership, separate from per-device resources.

mod allocation;
mod manager;
mod mode_selection;

pub(crate) use allocation::{
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, allocate_device_routes,
};
pub(crate) use manager::{
    DisplayTopologyBatchError, DisplayTopologyCollectionError, DisplayTopologyOwner,
};
pub(crate) use mode_selection::{
    DisplayConnectorModePolicy, DisplayDeviceModeSelectionError, select_device_mode_choices,
};
