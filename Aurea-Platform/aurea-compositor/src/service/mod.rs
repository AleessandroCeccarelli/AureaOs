// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland compositor service lifecycle and construction.

pub mod clipboard_bridge;
pub mod drag_overlay;
pub mod input_bridge;
mod native_factory;
pub mod renderer_input;
mod runtime;
mod scene_bridge;
mod source_registry;
mod wayland_identity;
pub mod wayland_outputs;
pub mod window_bridge;

pub use aurea_wayland::BufferUseLimits;
pub use native_factory::{SocketBindingPolicy, WaylandCompositorFactory};
pub use runtime::WaylandCompositorService;
pub use source_registry::{
    CompositorSourceControl, CompositorSourceId, CompositorSourceRegistryError,
};
pub use wayland_identity::WaylandPeerIdentityManager;
