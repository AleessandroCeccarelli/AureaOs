// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned Wayland protocol and server lifecycle services.
//!
//! This crate uses the native Wayland protocol implementation directly. It
//! deliberately contains no compositor framework dependency.

mod client_access;
mod core;
mod seat;
mod serials;
mod server;
mod socket;
pub(crate) mod xdg_shell;

pub use client_access::{WaylandClientId, WaylandClientLifecycle, WaylandPeerCredentials};
pub use core::{
    AUREA_WL_COMPOSITOR_VERSION, CompositorObjectData, FrameCompletion, FrameCompletionError,
    FrameSubmission, RegionObjectData, RegionOperation, SurfaceObjectData, SurfaceProtocolState,
    SurfaceRoleAssignmentError, SurfaceRoleKind, WaylandCoreState, WaylandSurfaceId,
};
pub use server::WaylandServer;
pub use socket::{MAX_WAYLAND_CLIENTS, validate_socket_name};

pub use seat::{AUREA_WL_SEAT_NAME, AUREA_WL_SEAT_VERSION, SeatObjectData, SeatProtocolState};
