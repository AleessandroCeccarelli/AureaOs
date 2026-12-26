// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG Shell protocol state, independent from Windowing policy and dispatch.

mod configure;
mod lifecycle;
mod role;

pub(super) use configure::{ConfigureQueue, ConfigureQueueError, ConfigureRecord};
pub(super) use lifecycle::{
    XdgSurfaceLifecycle, XdgSurfaceLifecycleError, XdgSurfacePhase,
};
pub(super) use role::XdgSurfaceRole;
