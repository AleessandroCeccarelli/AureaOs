// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The data a client is offered.

use std::sync::{Arc, Mutex, atomic::AtomicBool};

use wayland_server::protocol::wl_data_source::WlDataSource;

/// Object data of `wl_data_offer`: the source it reads from.
#[derive(Clone, Debug)]
pub struct OfferObjectData {
    pub source: WlDataSource,
    pub accepted: Arc<Mutex<Option<String>>>,
    pub selected_action: Arc<Mutex<u32>>,
    pub is_drag: bool,
    pub drop_performed: Arc<AtomicBool>,
}
