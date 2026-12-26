// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned DRM device identity, discovery paths and lifecycle.

mod descriptor;
mod lifecycle;
mod sysfs;

pub use descriptor::LinuxDrmDevice;
pub use lifecycle::{
    DrmDeviceLifecycle, DrmDeviceLifecycleError, DrmDevicePhase, DrmDeviceResource,
};
pub use sysfs::{DrmConnectorSysfsError, DrmConnectorSysfsPath, scan_connector_sysfs_path};
