// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device lifecycle split into focused services.

mod events;
mod hotplug;
mod lifecycle;
mod notifier;
mod reconcile;
mod surfaces;

pub(super) use hotplug::{changed_device, remove_device};
pub(super) use lifecycle::{add_device, close_managed_drm_device, open_and_integrate};
pub(in crate::server) use notifier::register_device_notifier;
pub(super) use surfaces::initialize_drm_surfaces;
