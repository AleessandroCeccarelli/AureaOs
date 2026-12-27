// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland compositor service lifecycle and construction.

mod native_factory;
mod runtime;
mod source_registry;
mod wayland_identity;

pub use native_factory::{SocketBindingPolicy, WaylandCompositorFactory};
pub use runtime::WaylandCompositorService;
mod wayland_identity_public {
    pub use super::wayland_identity::WaylandPeerIdentityManager;
}
pub use wayland_identity_public::WaylandPeerIdentityManager;
pub use source_registry::{
    CompositorSourceControl, CompositorSourceId, CompositorSourceRegistryError,
};
