// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_region operation capture.

use std::sync::{Arc, Mutex};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle,
    protocol::wl_region::{self, WlRegion},
};

/// Data attached to each client-created wl_region.
#[derive(Clone, Debug, Default)]
pub struct RegionObjectData {
    operations: Arc<Mutex<Vec<RegionOperation>>>,
}

impl RegionObjectData {
    /// Returns the ordered region operations received from the client.
    pub fn operations(&self) -> Vec<RegionOperation> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// An ordered geometric operation requested on a wl_region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionOperation {
    Add { x: i32, y: i32, width: i32, height: i32 },
    Subtract { x: i32, y: i32, width: i32, height: i32 },
}

impl Dispatch<WlRegion, RegionObjectData> for super::WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlRegion,
        request: wl_region::Request,
        data: &RegionObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        let operation = match request {
            wl_region::Request::Add { x, y, width, height } => {
                Some(RegionOperation::Add { x, y, width, height })
            }
            wl_region::Request::Subtract { x, y, width, height } => {
                Some(RegionOperation::Subtract { x, y, width, height })
            }
            wl_region::Request::Destroy => None,
            _ => None,
        };

        if let Some(operation) = operation {
            data.operations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(operation);
        }
    }
}
