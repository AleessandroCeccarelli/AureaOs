// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular construction boundary for the native Wayland compositor.

mod manager;
mod socket_binding;

pub use manager::WaylandCompositorFactory;
pub use socket_binding::SocketBindingPolicy;
