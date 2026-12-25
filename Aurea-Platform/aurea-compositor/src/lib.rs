// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native compositor service composition boundary.
//!
//! The compositor coordinates AureaOS-owned services through focused managers.
//! Device ownership, display policy, Wayland protocol resources, input delivery,
//! window lifecycle and rendering remain separate responsibilities.

mod drm_device_manager;
mod session_manager;

pub use drm_device_manager::{DrmDeviceManager, DrmDeviceManagerError};
pub use session_manager::{SessionManager, SessionManagerError};
