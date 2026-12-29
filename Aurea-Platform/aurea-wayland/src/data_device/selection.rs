// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The current selection and the events about it.

use wayland_server::protocol::wl_data_source::WlDataSource;

use crate::WaylandClientId;

/// What is currently selected.
#[derive(Clone, Debug)]
pub struct SelectionInfo {
    pub owner: WaylandClientId,
    pub mimes: Vec<String>,
    /// Counts selections; changes with every new owner.
    pub generation: u64,
}

/// What the Clipboard service is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionEvent {
    /// A client became the owner of the selection.
    Changed {
        owner: WaylandClientId,
        mimes: Vec<String>,
        generation: u64,
    },
    /// The selection is empty: its owner cleared or lost it.
    Cleared { generation: u64 },
}

#[derive(Debug, Default)]
pub struct Selection {
    pub source: Option<WlDataSource>,
    pub generation: u64,
}
