// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource identity and ownership for one xdg_surface.

use wayland_protocols::xdg::shell::server::xdg_surface::{
    self, XdgSurface,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource,
    protocol::wl_surface::WlSurface,
};

use crate::{
    WaylandClientId,
    core::SurfaceObjectData,
};

use super::{
    WmBaseChildLease,
    lifecycle::XdgSurfaceLifecycle,
};

/// User data attached to one xdg_surface resource.
#[derive(Debug)]
pub(super) struct XdgSurfaceObjectData {
    client_id: WaylandClientId,
    surface: SurfaceObjectData,
    surface_id: crate::WaylandSurfaceId,
    _wm_base_lease: WmBaseChildLease,
    lifecycle: std::sync::Mutex<XdgSurfaceLifecycle>,
}

impl XdgSurfaceObjectData {
    pub(super) fn new(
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
            lifecycle: std::sync::Mutex::new(XdgSurfaceLifecycle::default()),
        }
    }

    pub(super) fn surface_id(&self) -> &crate::WaylandSurfaceId {
        &self.surface_id
    }

    pub(super) fn surface(&self) -> &SurfaceObjectData {
        &self.surface
    }
}

impl Drop for XdgSurfaceObjectData {
    fn drop(&mut self) {
        self.surface.release_unroled_xdg_surface();
    }
}

impl Dispatch<XdgSurface, XdgSurfaceObjectData> for crate::core::WaylandCoreState {
    fn request(
        _state: &mut Self,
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
                let lifecycle = data.lifecycle.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if lifecycle.role().is_some() {
                    resource.post_error(
                        xdg_surface::Error::DefunctRoleObject as u32,
                        "xdg_surface destroyed before its role object",
                    );
                    return;
                }
                drop(lifecycle);
                resource.destroy();
            }
            xdg_surface::Request::GetToplevel { id }
            | xdg_surface::Request::GetPopup { id, .. } => {
                data_init.post_error(
                    id,
                    xdg_surface::Error::NotConstructed,
                    "XDG role resources are not available in this implementation stage",
                );
            }
            xdg_surface::Request::SetWindowGeometry { .. }
            | xdg_surface::Request::AckConfigure { .. } => {
                resource.post_error(
                    xdg_surface::Error::NotConstructed as u32,
                    "xdg_surface role has not been constructed",
                );
            }
            _ => {}
        }
    }
}

/// Resolves and claims a same-client wl_surface for an xdg_surface.
pub(super) fn claim_surface(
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
    Ok((data.clone(), crate::WaylandSurfaceId::from_resource(surface)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceClaimError {
    MissingSurfaceData,
    ClientMismatch,
    AlreadyAssociatedOrRoleAssigned,
}
