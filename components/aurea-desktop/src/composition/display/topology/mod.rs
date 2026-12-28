// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology ownership, separate from per-device resources.

mod allocation;
mod manager;

pub(crate) use allocation::{
    DisplayConnectorModeChoice, DisplayDeviceAllocationError, allocate_device_routes,
};
pub(crate) use manager::{DisplayTopologyBatchError, DisplayTopologyOwner};
