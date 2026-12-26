// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland dispatch and destructor lifecycle for xdg_toplevel.

use std::sync::{Arc, Mutex};

use wayland_protocols::xdg::shell::server::xdg_toplevel::{
    self, XdgToplevel,
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource};

use crate::WaylandClientId;

use super::lifecycle::{XdgSurfaceLifecycle, XdgSurfacePhase};

/// Data attached to one xdg_toplevel role object.
#[derive(Clone, Debug)]
pub(super) struct XdgToplevelObjectData {
    client_id: WaylandClientId,
    lifecycle: Arc<Mutex<XdgSurfaceLifecycle>>,
}

impl XdgToplevelObjectData {
    pub(super) fn new(
        client_id: WaylandClientId,
        lifecycle: Arc<Mutex<XdgSurfaceLifecycle>>,
    ) -> Self {
        Self { client_id, lifecycle }
    }
}

impl Dispatch<XdgToplevel, XdgToplevelObjectData> for crate::core::WaylandCoreState {
    fn request(
        _state: &mut Self,
        client: &Client,
        resource: &XdgToplevel,
        request: xdg_toplevel::Request,
        data: &XdgToplevelObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if data.client_id != WaylandClientId::from_client(client) {
            resource.post_error(
                xdg_toplevel::Error::InvalidParent as u32,
                "xdg_toplevel request client identity mismatch",
            );
            return;
        }

        match request {
            xdg_toplevel::Request::Destroy => {
                let mut lifecycle = data.lifecycle.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if lifecycle.phase() == XdgSurfacePhase::Destroyed
                    || lifecycle.phase() == XdgSurfacePhase::RoleDestroyed
                {
                    resource.post_error(
                        xdg_toplevel::Error::InvalidParent as u32,
                        "xdg_toplevel role already destroyed",
                    );
                    return;
                }
                if lifecycle.destroy_role().is_err() {
                    resource.post_error(
                        xdg_toplevel::Error::InvalidParent as u32,
                        "invalid xdg_toplevel destruction order",
                    );
                    return;
                }
                drop(lifecycle);
                resource.destroy();
            }
            // Metadata and interactive requests are handled in later,
            // separately owned toplevel subdomains.
            _ => {}
        }
    }
}
