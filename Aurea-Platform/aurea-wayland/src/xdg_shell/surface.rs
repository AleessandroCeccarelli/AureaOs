// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource identity and ownership for one xdg_surface.

use std::sync::{Arc, Mutex};

use wayland_protocols::xdg::shell::server::xdg_surface::{self, XdgSurface};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, protocol::wl_surface::WlSurface,
};

use crate::{WaylandClientId, core::SurfaceObjectData};

use super::{
    configure::XdgConfigureManager,
    lifecycle::XdgSurfaceLifecycle,
    toplevel::{XdgToplevelCommitHook, XdgToplevelState},
    window_geometry::{WindowGeometry, WindowGeometryManager},
    wm_base::WmBaseChildLease,
};

/// User data attached to one xdg_surface resource.
#[derive(Debug)]
pub(in crate::xdg_shell) struct XdgSurfaceObjectData {
    client_id: WaylandClientId,
    surface: SurfaceObjectData,
    surface_id: crate::WaylandSurfaceId,
    _wm_base_lease: WmBaseChildLease,
    lifecycle: Arc<Mutex<XdgSurfaceLifecycle>>,
    configure: Arc<Mutex<XdgConfigureManager>>,
    window_geometry: Arc<Mutex<WindowGeometryManager>>,
}

impl XdgSurfaceObjectData {
    pub(in crate::xdg_shell) fn new(
        client_id: WaylandClientId,
        surface: SurfaceObjectData,
        surface_id: crate::WaylandSurfaceId,
        wm_base_lease: WmBaseChildLease,
    ) -> Self {
        Self {
            client_id,
            surface,
            surface_id,
            _wm_base_lease: wm_base_lease,
            lifecycle: Arc::new(Mutex::new(XdgSurfaceLifecycle::default())),
            configure: Arc::new(Mutex::new(XdgConfigureManager::default())),
            window_geometry: Arc::new(Mutex::new(WindowGeometryManager::default())),
        }
    }

    pub(in crate::xdg_shell) fn surface_id(&self) -> &crate::WaylandSurfaceId {
        &self.surface_id
    }

    pub(in crate::xdg_shell) fn surface(&self) -> &SurfaceObjectData {
        &self.surface
    }

    pub(in crate::xdg_shell) fn lifecycle(&self) -> Arc<Mutex<XdgSurfaceLifecycle>> {
        Arc::clone(&self.lifecycle)
    }

    pub(in crate::xdg_shell) fn configure(&self) -> Arc<Mutex<XdgConfigureManager>> {
        Arc::clone(&self.configure)
    }

    pub(in crate::xdg_shell) fn window_geometry(&self) -> Arc<Mutex<WindowGeometryManager>> {
        Arc::clone(&self.window_geometry)
    }
}

impl Drop for XdgSurfaceObjectData {
    fn drop(&mut self) {
        self.surface.release_unroled_xdg_surface();
    }
}

impl Dispatch<XdgSurface, XdgSurfaceObjectData> for crate::core::WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &XdgSurface,
        request: xdg_surface::Request,
        data: &XdgSurfaceObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if data.client_id != WaylandClientId::from_client(client) {
            resource.post_error(
                xdg_surface::Error::NotConstructed as u32,
                "xdg_surface request client identity mismatch",
            );
            return;
        }

        match request {
            xdg_surface::Request::Destroy => {
                let mut lifecycle = data
                    .lifecycle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if lifecycle.destroy_surface().is_err() {
                    resource.post_error(
                        xdg_surface::Error::DefunctRoleObject as u32,
                        "xdg_surface destroyed before its role object",
                    );
                    return;
                }
                drop(lifecycle);
            }
            xdg_surface::Request::GetToplevel { id } => {
                let mut lifecycle = data
                    .lifecycle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if lifecycle.role().is_some() {
                    resource.post_error(
                        xdg_surface::Error::AlreadyConstructed as u32,
                        "xdg_surface role already assigned",
                    );
                    return;
                }
                if data
                    .surface
                    .assign_role(crate::SurfaceRoleKind::XdgToplevel)
                    .is_err()
                {
                    resource.post_error(
                        xdg_surface::Error::AlreadyConstructed as u32,
                        "wl_surface already has a role",
                    );
                    return;
                }
                if lifecycle
                    .assign_role(super::XdgSurfaceRole::Toplevel)
                    .is_err()
                {
                    resource.post_error(
                        xdg_surface::Error::AlreadyConstructed as u32,
                        "xdg_surface role already assigned",
                    );
                    return;
                }
                drop(lifecycle);
                let toplevel_state = Arc::new(Mutex::new(XdgToplevelState::default()));
                let events = crate::toplevel_events::ToplevelEventSink::new(
                    data.surface_id().clone(),
                    state.toplevel_events.clone(),
                );
                let toplevel = data_init.init(
                    id,
                    super::toplevel::XdgToplevelObjectData::new(
                        data.client_id.clone(),
                        data.lifecycle(),
                        Arc::clone(&toplevel_state),
                        events.clone(),
                    ),
                );
                let commit_hook = Arc::new(XdgToplevelCommitHook::new(
                    Arc::clone(&toplevel_state),
                    data.lifecycle(),
                    data.configure(),
                    resource.clone(),
                    toplevel,
                    super::toplevel::MapSizeSources {
                        window_geometry: data.window_geometry(),
                        buffer_size: data.surface.committed_size_reader(),
                    },
                    events.clone(),
                ));
                if !data.surface.install_commit_hook(commit_hook) {
                    resource.post_error(
                        xdg_surface::Error::AlreadyConstructed as u32,
                        "wl_surface already has a role-specific commit handler",
                    );
                    return;
                }
                events.created(data.client_id.clone());
            }
            xdg_surface::Request::GetPopup { id, .. } => {
                data_init.post_error(
                    id,
                    xdg_surface::Error::NotConstructed,
                    "xdg_popup role is not implemented yet",
                );
            }
            xdg_surface::Request::AckConfigure { serial } => {
                let acknowledged = data
                    .configure
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .acknowledge(serial);
                if acknowledged.is_err() {
                    resource.post_error(
                        xdg_surface::Error::InvalidSerial as u32,
                        "ack_configure references an unknown, stale, or already acknowledged serial",
                    );
                    return;
                }
                if data
                    .lifecycle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .acknowledge_initial_configure()
                    .is_err()
                {
                    resource.post_error(
                        xdg_surface::Error::InvalidSerial as u32,
                        "ack_configure is invalid in the current XDG lifecycle phase",
                    );
                }
            }
            xdg_surface::Request::SetWindowGeometry {
                x,
                y,
                width,
                height,
            } => {
                if data
                    .lifecycle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .role()
                    .is_none()
                {
                    resource.post_error(
                        xdg_surface::Error::NotConstructed as u32,
                        "window geometry requires an assigned XDG surface role",
                    );
                    return;
                }

                let geometry = match WindowGeometry::from_protocol(x, y, width, height) {
                    Ok(geometry) => geometry,
                    Err(super::window_geometry::WindowGeometryError::InvalidSize)
                    | Err(super::window_geometry::WindowGeometryError::EmptyEffectiveGeometry) => {
                        resource.post_error(
                            xdg_surface::Error::InvalidSize as u32,
                            "window geometry width and height must be positive",
                        );
                        return;
                    }
                };
                data.window_geometry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage(geometry);
            }
            _ => {}
        }
    }
}

/// Resolves and claims a same-client wl_surface for an xdg_surface.
pub(in crate::xdg_shell) fn claim_surface(
    client: &Client,
    surface: &WlSurface,
) -> Result<(SurfaceObjectData, crate::WaylandSurfaceId), SurfaceClaimError> {
    let Some(data) = surface.data::<SurfaceObjectData>() else {
        return Err(SurfaceClaimError::MissingSurfaceData);
    };
    if data.client_id() != &WaylandClientId::from_client(client) {
        return Err(SurfaceClaimError::ClientMismatch);
    }
    if !data.claim_xdg_surface() {
        return Err(SurfaceClaimError::AlreadyAssociatedOrRoleAssigned);
    }
    Ok((
        data.clone(),
        crate::WaylandSurfaceId::from_resource(surface),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) enum SurfaceClaimError {
    MissingSurfaceData,
    ClientMismatch,
    AlreadyAssociatedOrRoleAssigned,
}
