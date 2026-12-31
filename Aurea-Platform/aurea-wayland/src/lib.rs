// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned Wayland protocol and server lifecycle services.
//!
//! This crate uses the native Wayland protocol implementation directly. It
//! deliberately contains no compositor framework dependency.

mod activation;
mod client_access;
mod core;
mod data_device;
mod display_error;
mod output;
mod seat;
mod serials;
mod server;
pub mod shm;
mod socket;
mod toplevel_events;
pub(crate) mod xdg_shell;

pub use activation::{
    AUREA_XDG_ACTIVATION_VERSION, ActivationOrigin, ActivationRequest, ActivationRequestQueue,
    ActivationTokenRecord, ActivationTokenStore, IssueError, MAX_ACTIVATION_APP_ID_BYTES,
    MAX_ACTIVATION_REQUESTS, MAX_ACTIVATION_TOKENS, MAX_ACTIVATION_TOKENS_PER_CLIENT,
    MAX_INPUT_SERIALS_PER_CLIENT, UserInputProof, generate_token_secret,
};
pub use client_access::{WaylandClientId, WaylandClientLifecycle, WaylandPeerCredentials};
pub use core::{
    AUREA_WL_COMPOSITOR_VERSION, BufferUseAccountingError, BufferUseConsumer, BufferUseLease,
    BufferUseLeaseError, BufferUseLimits, CompositorObjectData, DamageRectangle, FrameCompletion,
    FrameCompletionError, FrameSubmission, RegionObjectData, RegionOperation, SurfaceBufferOffset,
    SurfaceBufferScale, SurfaceBufferTransform, SurfaceCommitSnapshot, SurfaceDamage,
    SurfaceObjectData, SurfaceProtocolState, SurfaceRoleAssignmentError, SurfaceRoleKind,
    SurfaceTreeChild, SurfaceTreeSnapshot, WaylandCoreState, WaylandSurfaceId,
};
pub use data_device::{
    AUREA_WL_DATA_DEVICE_MANAGER_VERSION, DragIconSnapshot, MAX_DATA_SOURCES_PER_CLIENT,
    MAX_MIME_TYPE_BYTES, MAX_MIME_TYPES_PER_SOURCE, SelectionEvent, SelectionInfo,
};
pub use output::{
    AUREA_WL_OUTPUT_VERSION, AUREA_XDG_OUTPUT_VERSION, LogicalRect, MAX_OUTPUT_TEXT_BYTES,
    MAX_WAYLAND_OUTPUTS, OUTPUT_SCALE_DENOMINATOR, OutputChanges, OutputDescriptionError,
    OutputRegistry, OutputRegistryError, WaylandOutputDescription, WaylandOutputId,
    WaylandOutputMode, WaylandOutputTransform, integer_scale, logical_rect,
};
pub use server::WaylandServer;
pub use shm::{
    AUREA_WL_SHM_VERSION, GeometryError, MAX_SHM_BUFFER_DIMENSION, MAX_SHM_BUFFERS_PER_POOL,
    MAX_SHM_BYTES_PER_CLIENT, MAX_SHM_POOL_BYTES, MAX_SHM_POOLS_PER_CLIENT, ShmBufferGeometry,
    ShmBufferInfo, ShmBufferObjectData, ShmFormat, ShmPixels, ShmPoolObjectData, ShmReadError,
    shm_buffer,
};
pub use socket::{MAX_WAYLAND_CLIENTS, validate_socket_name};
pub use toplevel_events::{
    BoundedSharedQueue, MAX_TOPLEVEL_EVENTS, ToplevelMapInfo, XdgToplevelEvent,
};
/// A live client surface, used by compositor subsystems such as drag visuals.
pub use wayland_server::protocol::wl_surface::WlSurface as WaylandSurface;

pub use seat::{
    AUREA_WL_SEAT_NAME, AUREA_WL_SEAT_VERSION, KeyRepeat, KeyboardModifiers, KeyboardObjectData,
    KeymapFile, MAX_KEYMAP_BYTES, PointerObjectData, SeatCapabilities, SeatError, SeatObjectData,
    SeatProtocolState,
};
