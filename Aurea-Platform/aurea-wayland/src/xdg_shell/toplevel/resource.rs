// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland dispatch and destructor lifecycle for xdg_toplevel.

use std::sync::{Arc, Mutex};

use wayland_protocols::xdg::shell::server::xdg_toplevel::{self, XdgToplevel};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource};

use crate::WaylandClientId;

use super::super::lifecycle::{XdgSurfaceLifecycle, XdgSurfacePhase};
use super::state::{SizeConstraintError, XdgToplevelState};

/// Data attached to one xdg_toplevel role object.
#[derive(Clone, Debug)]
pub(in crate::xdg_shell) struct XdgToplevelObjectData {
    client_id: WaylandClientId,
    lifecycle: Arc<Mutex<XdgSurfaceLifecycle>>,
    state: Arc<Mutex<XdgToplevelState>>,
    events: crate::toplevel_events::ToplevelEventSink,
}

impl XdgToplevelObjectData {
    pub(in crate::xdg_shell) fn new(
        client_id: WaylandClientId,
        lifecycle: Arc<Mutex<XdgSurfaceLifecycle>>,
        state: Arc<Mutex<XdgToplevelState>>,
        events: crate::toplevel_events::ToplevelEventSink,
    ) -> Self {
        Self {
            client_id,
            lifecycle,
            state,
            events,
        }
    }
}

impl Dispatch<XdgToplevel, XdgToplevelObjectData> for crate::core::WaylandCoreState {
    fn destroyed(
        _state: &mut Self,
        _client: wayland_server::backend::ClientId,
        _resource: &XdgToplevel,
        data: &XdgToplevelObjectData,
    ) {
        // Called once for the object, whether the client destroyed it or
        // disconnected.
        data.events.destroyed();
    }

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
            xdg_toplevel::Request::SetTitle { title } => {
                data.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_title(title);
            }
            xdg_toplevel::Request::SetAppId { app_id } => {
                data.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_app_id(app_id);
            }
            xdg_toplevel::Request::SetMinSize { width, height } => {
                let result = data
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_minimum(width, height);
                if let Err(error) = result {
                    let message = match error {
                        SizeConstraintError::NegativeDimension => {
                            "xdg_toplevel minimum dimensions must be non-negative"
                        }
                        SizeConstraintError::MinimumExceedsMaximum => {
                            "xdg_toplevel minimum size exceeds maximum size"
                        }
                    };
                    resource.post_error(xdg_toplevel::Error::InvalidSize as u32, message);
                }
            }
            xdg_toplevel::Request::SetMaxSize { width, height } => {
                let result = data
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_maximum(width, height);
                if let Err(error) = result {
                    let message = match error {
                        SizeConstraintError::NegativeDimension => {
                            "xdg_toplevel maximum dimensions must be non-negative"
                        }
                        SizeConstraintError::MinimumExceedsMaximum => {
                            "xdg_toplevel maximum size is smaller than minimum size"
                        }
                    };
                    resource.post_error(xdg_toplevel::Error::InvalidSize as u32, message);
                }
            }
            xdg_toplevel::Request::SetParent { parent } => {
                // A parent must be a live toplevel of the same client and not
                // the toplevel itself; anything else leaves the window
                // without a parent.
                let own = data.events.surface();
                let parent_surface = parent
                    .as_ref()
                    .and_then(|parent| parent.data::<XdgToplevelObjectData>())
                    .filter(|parent| parent.client_id == data.client_id)
                    .map(|parent| parent.events.surface().clone());
                if parent_surface.as_ref() == Some(own) {
                    resource.post_error(
                        xdg_toplevel::Error::InvalidParent as u32,
                        "xdg_toplevel cannot be its own parent",
                    );
                    return;
                }
                data.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_parent(parent_surface);
            }
            xdg_toplevel::Request::Destroy => {
                let mut lifecycle = data
                    .lifecycle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if lifecycle.phase() == XdgSurfacePhase::Destroyed
                    || lifecycle.phase() == XdgSurfacePhase::RoleDestroyed
                {
                    return;
                }
                if lifecycle.destroy_role().is_err() {
                    // This is an internal lifecycle invariant failure. There
                    // is no xdg_toplevel protocol error for invalid destruction.
                    return;
                }
                drop(lifecycle);
            }
            // Interactive grabs and window-state requests require their own managers and authoritative
            // Windowing/input/output contracts; they remain deferred.
            _ => {}
        }
    }
}
