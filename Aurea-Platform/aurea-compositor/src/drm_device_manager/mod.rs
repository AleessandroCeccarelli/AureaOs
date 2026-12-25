// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM discovery, session acquisition and device lifetime coordination.

mod error;
mod managed_device;
mod manager;

pub use error::DrmDeviceManagerError;
pub use manager::DrmDeviceManager;
