// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland drag-and-drop client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable client adapter for Wayland `wl_data_device` drag-and-drop.
//!
//! Each application host keeps [`WaylandDragDropClient`] in its own Wayland
//! event-loop state and delegates protocol objects with
//! [`delegate_aurea_drag_drop!`]. Payload providers run on worker threads;
//! all Wayland proxy calls remain on the host's event-loop thread.

mod client;
mod protocol;
mod transfer;

pub use aurea_desktop_api::drag_drop::{
    DragAction, DragDataProvider, DragDataReader, DragDropTarget, DragEvent, DragOffer,
    DragOperation, DragPosition,
};
pub use client::{DragDropError, WaylandDragDropClient};
#[doc(hidden)]
pub use protocol::{__private, device_event, manager_event, offer_event, source_event};
pub use protocol::{DeviceData, DragDropHost, ManagerData, OfferData, SourceData};
