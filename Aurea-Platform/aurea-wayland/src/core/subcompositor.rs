// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native wl_subcompositor and wl_subsurface protocol resources.

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, Resource,
    protocol::{
        wl_subcompositor::{self, WlSubcompositor},
        wl_subsurface::{self, WlSubsurface},
        wl_surface::WlSurface,
    },
};

use super::{
    WaylandCoreState,
    surface::{SurfaceObjectData, WaylandSurfaceId},
    surface_tree::{StackReference, SubsurfacePosition},
};

pub(super) const AUREA_WL_SUBCOMPOSITOR_VERSION: u32 = 1;

/// Data attached to a client-bound wl_subcompositor resource.
#[derive(Debug, Default)]
pub(super) struct SubcompositorObjectData;

/// Data attached to one wl_subsurface role resource.
#[derive(Clone, Debug)]
pub(super) struct SubsurfaceObjectData {
    child: WaylandSurfaceId,
    parent: WaylandSurfaceId,
}

impl SubsurfaceObjectData {
    fn new(child: WaylandSurfaceId, parent: WaylandSurfaceId) -> Self {
        Self { child, parent }
    }
}

impl GlobalDispatch<WlSubcompositor, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<WlSubcompositor>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, SubcompositorObjectData);
    }
}

impl Dispatch<WlSubcompositor, SubcompositorObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &WlSubcompositor,
        request: wl_subcompositor::Request,
        _data: &SubcompositorObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_subcompositor::Request::Destroy => {}
            wl_subcompositor::Request::GetSubsurface {
                id,
                surface,
                parent,
            } => {
                let Some(child_data) = surface.data::<SurfaceObjectData>() else {
                    resource.post_error(
                        wl_subcompositor::Error::BadSurface as u32,
                        "subsurface target has no live wl_surface state",
                    );
                    return;
                };
                let Some(parent_data) = parent.data::<SurfaceObjectData>() else {
                    resource.post_error(
                        wl_subcompositor::Error::BadParent as u32,
                        "subsurface parent has no live wl_surface state",
                    );
                    return;
                };

                let child_id = WaylandSurfaceId::from_resource(&surface);
                let parent_id = WaylandSurfaceId::from_resource(&parent);

                if child_data.client_id() != parent_data.client_id()
                    || child_data.has_xdg_surface_association()
                    || child_data
                        .role()
                        .is_some_and(|role| role != super::surface::SurfaceRoleKind::Subsurface)
                {
                    resource.post_error(
                        wl_subcompositor::Error::BadSurface,
                        "subsurface target is owned by another client or already has a role",
                    );
                    return;
                }

                if let Err(error) = state
                    .surface_tree
                    .can_attach_subsurface(&parent_id, &child_id)
                {
                    let code = match error {
                        super::surface_tree::SurfaceTreeError::SelfParent
                        | super::surface_tree::SurfaceTreeError::ParentCycle => {
                            wl_subcompositor::Error::BadParent
                        }
                        _ => wl_subcompositor::Error::BadSurface,
                    };
                    resource
                        .post_error(code as u32, "invalid subsurface parent/child relationship");
                    return;
                }

                if child_data.claim_subsurface_role().is_err() {
                    resource.post_error(
                        wl_subcompositor::Error::BadSurface as u32,
                        "subsurface target already has an incompatible role",
                    );
                    return;
                }

                if state
                    .surface_tree
                    .attach_subsurface(&parent_id, &child_id)
                    .is_err()
                {
                    resource.post_error(
                        wl_subcompositor::Error::BadParent as u32,
                        "subsurface relationship could not be created",
                    );
                    return;
                }

                data_init.init(id, SubsurfaceObjectData::new(child_id, parent_id));
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSubsurface, SubsurfaceObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &WlSubsurface,
        request: wl_subsurface::Request,
        data: &SubsurfaceObjectData,
        display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // Per Wayland semantics, a wl_subsurface whose child surface or
        // parent surface has gone away is inert. Its destructor remains valid.
        if !matches!(&request, wl_subsurface::Request::Destroy)
            && !state
                .surface_tree
                .is_subsurface_live(&data.child, &data.parent)
        {
            return;
        }

        match request {
            wl_subsurface::Request::Destroy => {
                let orphaned_commits = state.surface_tree.remove_subsurface(&data.child);
                for orphaned_surface in orphaned_commits {
                    state.apply_cached_surface(&orphaned_surface, display);
                    state.release_cached_subtree(&orphaned_surface, display);
                }
            }
            wl_subsurface::Request::SetPosition { x, y } => {
                let _ = state
                    .surface_tree
                    .stage_position(&data.child, SubsurfacePosition { x, y });
            }
            wl_subsurface::Request::PlaceAbove { sibling } => {
                if let Err(_) = stage_relative_stack(state, &data.child, sibling, true) {
                    resource.post_error(
                        wl_subsurface::Error::BadSurface as u32,
                        "place_above target is not the parent or a sibling",
                    );
                }
            }
            wl_subsurface::Request::PlaceBelow { sibling } => {
                if let Err(_) = stage_relative_stack(state, &data.child, sibling, false) {
                    resource.post_error(
                        wl_subsurface::Error::BadSurface as u32,
                        "place_below target is not the parent or a sibling",
                    );
                }
            }
            wl_subsurface::Request::SetSync => {
                let _ = state.surface_tree.set_mode(
                    &data.child,
                    super::surface_tree::SubsurfaceMode::Synchronized,
                );
            }
            wl_subsurface::Request::SetDesync => {
                let flush_child = state
                    .surface_tree
                    .set_mode(
                        &data.child,
                        super::surface_tree::SubsurfaceMode::Desynchronized,
                    )
                    .unwrap_or(false);
                if flush_child {
                    state.apply_cached_surface(&data.child, display);
                    state.release_cached_subtree(&data.child, display);
                }
            }
            _ => {}
        }
    }
}

fn stage_relative_stack(
    state: &mut WaylandCoreState,
    child: &WaylandSurfaceId,
    sibling: WlSurface,
    above: bool,
) -> Result<(), ()> {
    let sibling_id = WaylandSurfaceId::from_resource(&sibling);
    let reference = if sibling_id == *child {
        return Err(());
    } else if sibling_id == state.surface_tree.parent_of(child).ok_or(())? {
        StackReference::Parent
    } else {
        StackReference::Sibling(sibling_id)
    };
    state
        .surface_tree
        .stage_stacking(child, reference, above)
        .map_err(|_| ())
}
