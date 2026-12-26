// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland compositor service lifecycle.

mod runtime;
mod source_registry;

pub use runtime::WaylandCompositorService;
pub use source_registry::{
    CompositorSourceControl, CompositorSourceId, CompositorSourceRegistryError,
};
