// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_data_device_manager: the Wayland clipboard (selection).
//!
//! One selection exists, owned by at most one client's `wl_data_source`. The
//! client that has keyboard focus is offered it through its `wl_data_device`
//! objects. The compositor can also observe the selection and read it, which
//! is how the Clipboard service captures history; it decides what to keep.
//!
//! Drag and drop is managed by `drag_drop`: `start_drag` requires the active
//! pointer grab, targets receive Wayland offers and motion/drop events, and
//! MIME types and actions are negotiated through the data-offer protocol.
//!
//! - `limits`: bounds on mime types and objects
//! - `source`: the data a client offers
//! - `offer`: the data a client is offered
//! - `selection`: the current selection and its events
//! - `binds`: the data devices each client bound
//! - `runtime`: the state gathered
//! - `dispatch`: binds and requests of the four interfaces
//! - `delivery`: telling clients about the selection
//! - `api`: what the compositor calls

mod api;
mod binds;
mod delivery;
mod dispatch;
mod drag_drop;
mod limits;
mod offer;
mod runtime;
mod selection;
mod source;

pub use drag_drop::DragIconSnapshot;
pub use limits::{MAX_DATA_SOURCES_PER_CLIENT, MAX_MIME_TYPE_BYTES, MAX_MIME_TYPES_PER_SOURCE};
pub use selection::{SelectionEvent, SelectionInfo};

pub(crate) use runtime::DataDeviceRuntime;

/// Highest wl_data_device_manager version implemented. Version 3 adds
/// drag-and-drop actions, which are accepted and ignored.
pub const AUREA_WL_DATA_DEVICE_MANAGER_VERSION: u32 = 3;
