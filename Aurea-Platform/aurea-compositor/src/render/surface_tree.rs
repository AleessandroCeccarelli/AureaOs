// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ordered SHM snapshots for complete Wayland surface trees.

use std::sync::Arc;

#[cfg(feature = "drm")]
use smithay::{
    reexports::wayland_server::protocol::wl_buffer::WlBuffer,
    wayland::compositor::{BufferAssignment, SurfaceAttributes},
};
use smithay::{
    reexports::wayland_server::{Resource, backend::ObjectId, protocol::wl_surface::WlSurface},
    utils::{Logical, Point, Transform},
    wayland::compositor::{
        SubsurfaceCachedState, SurfaceData, TraversalAction, with_surface_tree_downward,
    },
};

use super::{shm_buffer::ShmBufferSnapshot, shm_surface::surface_render_snapshot};

/// One owned surface image and its accumulated global logical position.
pub struct SurfaceTreeSnapshot {
    /// Wayland surface represented by this snapshot.
    pub surface: WlSurface,
    /// Full Wayland object identity; unlike protocol_id, this is not reused.
    pub surface_id: ObjectId,
    pub location: Point<i32, Logical>,
    pub revision: u64,
    pub snapshot: Arc<ShmBufferSnapshot>,
    pub buffer_scale: i32,
    pub buffer_transform: Transform,
    /// Scale applied only when this snapshot belongs to the pointer cursor tree.
    pub cursor_scale: f64,
    /// Global logical point around which cursor scaling is anchored.
    pub cursor_anchor: Option<Point<i32, Logical>>,
}

#[derive(Clone, Copy)]
struct TraversalLocation {
    origin: Point<i32, Logical>,
    is_root: bool,
}

/// Collects all available SHM snapshots in Smithay's surface-tree render order.
///
/// Child locations are accumulated from each committed subsurface position.
/// The traversal order matches Smithay's own surface-tree render-element
/// traversal, preserving the stacking order of subsurfaces.
/// Collects every live Wayland surface identity in tree traversal order.
///
/// Surfaces without an attached SHM buffer are included. This lets resource
/// caches distinguish a live but currently non-renderable surface from one
/// that has been destroyed or unmapped.
pub fn collect_surface_tree_surfaces(root: &WlSurface) -> Vec<WlSurface> {
    let mut surfaces = Vec::new();

    with_surface_tree_downward(
        root,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |surface, _, _| surfaces.push(surface.clone()),
        |_, _, _| true,
    );

    surfaces
}

pub fn collect_surface_tree_ids(root: &WlSurface) -> Vec<ObjectId> {
    let mut surface_ids = Vec::new();

    with_surface_tree_downward(
        root,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |surface, _, _| surface_ids.push(surface.id()),
        |_, _, _| true,
    );

    surface_ids
}

pub fn collect_surface_tree_snapshots(
    root: &WlSurface,
    root_location: Point<i32, Logical>,
) -> Vec<SurfaceTreeSnapshot> {
    let mut snapshots = Vec::new();

    with_surface_tree_downward(
        root,
        TraversalLocation {
            origin: root_location,
            is_root: true,
        },
        |_, states, parent| {
            let location = surface_location(states, *parent);
            TraversalAction::DoChildren(TraversalLocation {
                origin: location,
                is_root: false,
            })
        },
        |surface, states, parent| {
            let location = surface_location(states, *parent);
            if let Some(render_snapshot) = surface_render_snapshot(surface) {
                snapshots.push(SurfaceTreeSnapshot {
                    surface: surface.clone(),
                    surface_id: surface.id(),
                    location,
                    revision: render_snapshot.revision,
                    snapshot: render_snapshot.snapshot,
                    buffer_scale: render_snapshot.buffer_scale,
                    buffer_transform: render_snapshot.buffer_transform,
                    cursor_scale: 1.0,
                    cursor_anchor: None,
                });
            }
        },
        |_, _, _| true,
    );

    snapshots
}

fn surface_location(states: &SurfaceData, parent: TraversalLocation) -> Point<i32, Logical> {
    let offset = if parent.is_root {
        Point::from((0, 0))
    } else {
        let mut subsurface = states.cached_state.get::<SubsurfaceCachedState>();
        subsurface.current().location
    };

    resolve_surface_location(parent.origin, parent.is_root, offset)
}

fn resolve_surface_location(
    origin: Point<i32, Logical>,
    is_root: bool,
    offset: Point<i32, Logical>,
) -> Point<i32, Logical> {
    if is_root { origin } else { origin + offset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_surface_keeps_toplevel_location() {
        let location = Point::<i32, Logical>::from((120, 80));
        let parent = TraversalLocation {
            origin: location,
            is_root: true,
        };

        assert_eq!(
            resolve_surface_location(parent.origin, parent.is_root, Point::from((9, 9))),
            Point::from((120, 80))
        );
    }

    #[test]
    fn child_locations_accumulate_parent_origin_and_subsurface_offset() {
        let parent = Point::<i32, Logical>::from((120, 80));
        let offset = Point::<i32, Logical>::from((24, -12));

        assert_eq!(
            resolve_surface_location(parent, false, offset),
            Point::from((144, 68))
        );
    }

    #[test]
    fn nested_subsurface_offsets_accumulate_in_parent_space() {
        let root = Point::<i32, Logical>::from((100, 50));
        let child = Point::<i32, Logical>::from((20, 10));
        let grandchild = Point::<i32, Logical>::from((-5, 8));

        let child_origin = resolve_surface_location(root, false, child);
        assert_eq!(
            resolve_surface_location(child_origin, false, grandchild),
            Point::from((115, 68))
        );
    }
}

/// One retained DMA-BUF surface and its accumulated global logical position.
///
/// The import layout owns a strong reference to the client DMA-BUF, keeping
/// every plane descriptor alive while the renderer imports or samples it.
#[cfg(feature = "drm")]
pub struct SurfaceTreeDmabufSnapshot {
    /// Wayland surface represented by this snapshot.
    pub surface: WlSurface,
    /// Full Wayland object identity used by the renderer texture cache.
    pub surface_id: ObjectId,
    /// Strong Wayland resource reference retained until the renderer releases this snapshot.
    /// Keeping only the DMA-BUF file descriptors alive is insufficient: the client must not
    /// receive `wl_buffer.release` while the GPU may still be reading the buffer.
    pub buffer: WlBuffer,
    /// Global logical origin after accumulating subsurface positions.
    pub location: Point<i32, Logical>,
    /// Validated dimensions, DRM format, modifier and per-plane metadata.
    pub layout: crate::render::dmabuf_layout::DmabufImportLayout,
    /// Committed buffer scale.
    pub buffer_scale: i32,
    /// Committed Wayland buffer transform.
    pub buffer_transform: Transform,
    /// Whether this snapshot belongs to the client-provided cursor surface tree.
    pub is_cursor: bool,
    /// Scale applied only when this snapshot belongs to the pointer cursor tree.
    pub cursor_scale: f64,
    /// Global logical point around which cursor scaling is anchored.
    pub cursor_anchor: Option<Point<i32, Logical>>,
}

/// Collects DMA-BUF-backed surfaces in the same stacking order as SHM snapshots.
///
/// This snapshot preserves validated DMA-BUF ownership and surface placement.
/// The active Smithay GLES surface-tree renderer performs the actual import;
/// this metadata path is retained for ordered scene bookkeeping and lifecycle tracking.
#[cfg(feature = "drm")]
pub fn collect_surface_tree_dmabuf_snapshots(
    root: &WlSurface,
    root_location: Point<i32, Logical>,
) -> Vec<SurfaceTreeDmabufSnapshot> {
    let mut snapshots = Vec::new();

    with_surface_tree_downward(
        root,
        TraversalLocation {
            origin: root_location,
            is_root: true,
        },
        |_, states, parent| {
            let location = surface_location(states, *parent);
            TraversalAction::DoChildren(TraversalLocation {
                origin: location,
                is_root: false,
            })
        },
        |surface, states, parent| {
            let location = surface_location(states, *parent);
            if let Some(snapshot) = surface_dmabuf_snapshot(surface) {
                snapshots.push(SurfaceTreeDmabufSnapshot {
                    surface: surface.clone(),
                    surface_id: surface.id(),
                    buffer: snapshot.buffer,
                    location,
                    layout: snapshot.layout,
                    buffer_scale: snapshot.buffer_scale,
                    buffer_transform: snapshot.buffer_transform,
                    is_cursor: false,
                    cursor_scale: 1.0,
                    cursor_anchor: None,
                });
            }
        },
        |_, _, _| true,
    );

    snapshots
}

/// Shared registry map for Wayland DMA-BUF attachment ownership.
#[cfg(feature = "drm")]
type DmabufUseMap = std::collections::HashMap<ObjectId, (WlBuffer, usize)>;

#[cfg(feature = "drm")]
type SharedDmabufUseMap = std::sync::Arc<std::sync::Mutex<DmabufUseMap>>;

/// Tracks the DMA-BUF currently retained by one surface.
///
/// A replaced buffer remains retained until the compositor's renderer-specific
/// completion boundary releases its surface use. The registry tracks Wayland
/// attachment ownership independently from GPU import and sampling.
#[cfg(feature = "drm")]
#[derive(Default)]
struct SurfaceDmabufBufferState {
    current: std::sync::Mutex<Option<WlBuffer>>,
    registry: std::sync::Mutex<Option<std::sync::Weak<std::sync::Mutex<DmabufUseMap>>>>,
}

#[cfg(feature = "drm")]
impl Drop for SurfaceDmabufBufferState {
    fn drop(&mut self) {
        let current = self
            .current
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let registry = self
            .registry
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (Some(buffer), Some(registry)) = (current.take(), registry.as_ref()) else {
            return;
        };
        if let Some(registry) = registry.upgrade() {
            release_dmabuf_surface_use(&registry, &buffer);
        }
    }
}

/// Tracks how many live Wayland surfaces currently reference each DMA-BUF.
///
/// A wl_buffer may be attached to more than one surface. Sending
/// wl_buffer.release when only one surface replaces it would let the client
/// recycle memory still sampled by another surface.
#[cfg(feature = "drm")]
#[derive(Clone, Default)]
pub struct DmabufBufferUseRegistry {
    buffers: SharedDmabufUseMap,
}

#[cfg(feature = "drm")]
fn release_dmabuf_surface_use(
    registry: &std::sync::Mutex<DmabufUseMap>,
    buffer: &WlBuffer,
) {
    let mut buffers = registry
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let id = buffer.id();
    let should_release = if let Some((_, uses)) = buffers.get_mut(&id) {
        *uses = uses.saturating_sub(1);
        *uses == 0
    } else {
        false
    };
    if should_release
        && let Some((buffer, _)) = buffers.remove(&id)
    {
        drop(buffers);
        smithay::backend::renderer::utils::Buffer::with_implicit(buffer).release();
    }
}

#[cfg(feature = "drm")]
impl DmabufBufferUseRegistry {
    fn retain(&self, buffer: WlBuffer) {
        let mut buffers = self
            .buffers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = buffer.id();
        buffers
            .entry(id)
            .and_modify(|(_, uses)| *uses = uses.saturating_add(1))
            .or_insert((buffer, 1));
    }

    fn release_surface_use(&self, buffer: &WlBuffer) {
        release_dmabuf_surface_use(&self.buffers, buffer);
    }

    /// Drops registry ownership when the client destroys the wl_buffer object.
    pub fn buffer_destroyed(&self, buffer: &WlBuffer) {
        self.buffers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&buffer.id());
    }
}

/// Updates retained DMA-BUF ownership throughout a committed surface tree.
///
/// A buffer remains unreleased while it is the surface's current attachment.
/// Replacing it, detaching it, or switching to SHM releases the old buffer.
#[cfg(feature = "drm")]
pub fn update_surface_tree_dmabuf_buffer_lifecycle(
    root: &WlSurface,
    registry: &mut DmabufBufferUseRegistry,
) {
    use smithay::wayland::dmabuf::get_dmabuf;

    with_surface_tree_downward(
        root,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |surface, _, _| {
            let change = with_surface_states(surface, |states| {
                let next = {
                    let mut attributes = states.cached_state.get::<SurfaceAttributes>();
                    match attributes.current().buffer.as_ref() {
                        Some(BufferAssignment::NewBuffer(buffer)) if get_dmabuf(buffer).is_ok() => {
                            Some(buffer.clone())
                        }
                        Some(BufferAssignment::NewBuffer(_)) | Some(BufferAssignment::Removed) => {
                            None
                        }
                        None => return None,
                    }
                };

                let state = states
                    .data_map
                    .get_or_insert_threadsafe(SurfaceDmabufBufferState::default);
                let mut current = state
                    .current
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut registry_slot = state
                    .registry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *registry_slot = Some(std::sync::Arc::downgrade(&registry.buffers));
                if *current == next {
                    return None;
                }
                let previous = std::mem::replace(&mut *current, next.clone());
                Some((previous, next))
            });

            if let Some((previous, next)) = change {
                if let Some(next) = next {
                    registry.retain(next);
                }
                if let Some(previous) = previous {
                    registry.release_surface_use(&previous);
                }
            }
        },
        |_, _, _| true,
    );
}

#[cfg(feature = "drm")]
fn with_surface_states<T>(surface: &WlSurface, callback: impl FnOnce(&SurfaceData) -> T) -> T {
    smithay::wayland::compositor::with_states(surface, callback)
}

#[cfg(feature = "drm")]
struct SurfaceDmabufSnapshot {
    buffer: WlBuffer,
    layout: crate::render::dmabuf_layout::DmabufImportLayout,
    buffer_scale: i32,
    buffer_transform: Transform,
}

#[cfg(feature = "drm")]
fn surface_dmabuf_snapshot(surface: &WlSurface) -> Option<SurfaceDmabufSnapshot> {
    use smithay::wayland::{compositor::with_states, dmabuf::get_dmabuf};

    with_states(surface, |states| {
        let (buffer, buffer_scale, buffer_transform) = {
            let mut attributes = states.cached_state.get::<SurfaceAttributes>();
            let current = attributes.current();
            let buffer = match current.buffer.as_ref()? {
                BufferAssignment::NewBuffer(buffer) => buffer.clone(),
                BufferAssignment::Removed => return None,
            };
            (buffer, current.buffer_scale, current.buffer_transform)
        };

        if buffer_scale <= 0 {
            return None;
        }

        let dmabuf = get_dmabuf(&buffer).ok()?;
        let layout = crate::render::dmabuf_layout::DmabufImportLayout::from_dmabuf(dmabuf).ok()?;
        Some(SurfaceDmabufSnapshot {
            buffer,
            layout,
            buffer_scale,
            buffer_transform: buffer_transform.into(),
        })
    })
}
