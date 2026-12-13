// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland surface-tree composition, hit testing and buffer snapshot ordering.

use std::{collections::HashMap, sync::Arc};

use super::surface_tree::{collect_surface_tree_ids, collect_surface_tree_snapshots};
use super::*;
use crate::render::shm_buffer::ShmBufferSnapshot;
use smithay::{
    backend::renderer::{
        ImportAll, Renderer,
        element::{
            Kind,
            surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
        },
    },
    desktop::{PopupManager, WindowSurfaceType, utils::under_from_surface_tree},
    utils::Physical,
};

impl<'a> RenderScene<'a> {
    /// Builds bounded previews from committed SHM buffers in mapped
    /// toplevel surface trees. The largest available tree buffer is used as
    /// a representative image; the full tree is not yet composited. DMA-BUF-
    /// only windows are omitted until a safe renderer-side capture path exists.
    pub fn window_preview_snapshots(
        &self,
        max_width: u32,
        max_height: u32,
    ) -> Vec<(String, u64, crate::render::shm_buffer::ShmBufferSnapshot)> {
        use std::hash::{Hash, Hasher};

        self.toplevels
            .iter()
            .filter_map(|toplevel| {
                let surface = toplevel.surface.wl_surface();
                let mut identity = std::collections::hash_map::DefaultHasher::new();
                surface.id().hash(&mut identity);
                let stable_id = format!("{:016x}", identity.finish());

                // A root surface may be bufferless while a client renders all
                // visible content through subsurfaces. Prefer the largest
                // committed SHM buffer in the complete tree as a useful
                // bounded preview until a composed multi-surface capture path
                // is available.
                let tree = collect_surface_tree_snapshots(surface, toplevel.location);
                let mut revision = std::collections::hash_map::DefaultHasher::new();
                let mut largest = None;
                for item in tree {
                    item.surface_id.hash(&mut revision);
                    item.revision.hash(&mut revision);
                    let area = u64::from(item.snapshot.width())
                        .saturating_mul(u64::from(item.snapshot.height()));
                    if largest.as_ref().is_none_or(
                        |(current_area, _): &(u64, Arc<ShmBufferSnapshot>)| area > *current_area,
                    ) {
                        largest = Some((area, Arc::clone(&item.snapshot)));
                    }
                }
                let (_, snapshot) = largest?;
                let thumbnail = snapshot.thumbnail(max_width, max_height).ok()?;
                Some((stable_id, revision.finish(), thumbnail))
            })
            .collect()
    }

    /// Returns bounded SHM thumbnails keyed by stable Dock window identity.
    ///
    /// DMA-BUF-only windows are intentionally omitted until their producer
    /// synchronization and renderer-side import path can be captured safely.
    pub fn dock_window_preview_snapshots(
        &self,
        window_ids: &[u64],
        max_width: u32,
        max_height: u32,
    ) -> Vec<(u64, u64, crate::render::shm_buffer::ShmBufferSnapshot)> {
        use std::hash::{Hash, Hasher};

        self.toplevels
            .iter()
            .filter(|toplevel| window_ids.contains(&toplevel.dock_window_id))
            .filter_map(|toplevel| {
                let tree = collect_surface_tree_snapshots(
                    toplevel.surface.wl_surface(),
                    toplevel.location,
                );
                let mut revision = std::collections::hash_map::DefaultHasher::new();
                let mut largest = None;
                for item in tree {
                    item.surface_id.hash(&mut revision);
                    item.revision.hash(&mut revision);
                    let area = u64::from(item.snapshot.width())
                        .saturating_mul(u64::from(item.snapshot.height()));
                    if largest.as_ref().is_none_or(
                        |(current_area, _): &(u64, Arc<ShmBufferSnapshot>)| area > *current_area,
                    ) {
                        largest = Some((area, Arc::clone(&item.snapshot)));
                    }
                }
                let (_, snapshot) = largest?;
                let thumbnail = snapshot.thumbnail(max_width, max_height).ok()?;
                Some((toplevel.dock_window_id, revision.finish(), thumbnail))
            })
            .collect()
    }

    /// Returns the topmost client surface under a global logical pointer position.
    ///
    /// Smithay applies committed surface geometry and input regions, including
    /// subsurface stacking. The returned origin is in global logical coordinates.
    pub fn surface_under(
        &self,
        point: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<i32, Logical>, &'a ToplevelSurface)> {
        for toplevel in self.toplevels.iter().rev() {
            let root = toplevel.surface.wl_surface();
            let popups = PopupManager::popups_for_surface(root).collect::<Vec<_>>();

            // Smithay yields nested children before their parents; preserve that
            // order here so the deepest/topmost popup wins hit testing.
            for (popup, popup_offset) in popups {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                if let Some((surface, location)) = under_from_surface_tree(
                    popup.wl_surface(),
                    point,
                    popup_origin,
                    WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE,
                ) {
                    return Some((surface, location, toplevel.surface));
                }
            }

            if let Some((surface, location)) = under_from_surface_tree(
                root,
                point,
                toplevel.location,
                WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE,
            ) {
                return Some((surface, location, toplevel.surface));
            }
        }

        None
    }

    /// Returns the topmost toplevel containing a client surface at this point.
    pub fn toplevel_under(&self, point: Point<f64, Logical>) -> Option<&'a ToplevelSurface> {
        self.surface_under(point).map(|(_, _, toplevel)| toplevel)
    }

    /// Imports mapped toplevel surface trees as Smithay render elements.
    ///
    /// Window and output positions are stored in logical coordinates. Elements
    /// are positioned relative to the output origin and converted to physical
    /// pixels using the target output's scale factor.
    pub fn render_elements<R>(
        &self,
        renderer: &mut R,
        scale: f64,
        output_origin: (i32, i32),
        transition_offset: i32,
    ) -> Vec<WaylandSurfaceRenderElement<R>>
    where
        R: Renderer + ImportAll,
        R::TextureId: Clone + 'static,
    {
        let mut elements = Vec::new();

        // DrmCompositor consumes elements front-to-back. WindowManager stores
        // toplevels bottom-to-top, while Smithay's surface-tree renderer already
        // emits each tree from the nearest surface to the deepest subsurface.
        for toplevel in self.toplevels.iter().rev() {
            let visual_location = toplevel.transition.map(|frame| frame.bounds).map_or(toplevel.location, |bounds| Point::from((bounds.x.round() as i32, bounds.y.round() as i32)));
            let opacity = toplevel.transition.map_or(1.0, |frame| frame.opacity.clamp(0.0, 1.0));
            let location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(visual_location.x) - f64::from(output_origin.0),
                f64::from(visual_location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round()
                + Point::<i32, Physical>::from((transition_offset, 0));

            let root = toplevel.surface.wl_surface();
            // PopupManager yields nested popups before their parents. Keep that
            // order so the visually topmost popup precedes its owner in the
            // front-to-back element list.
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                let popup_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                    f64::from(popup_origin.x) - f64::from(output_origin.0),
                    f64::from(popup_origin.y) - f64::from(output_origin.1),
                ))
                .to_physical(scale)
                .to_i32_round()
                    + Point::<i32, Physical>::from((transition_offset, 0));

                elements.extend(render_elements_from_surface_tree(
                    renderer,
                    popup.wl_surface(),
                    popup_location,
                    scale,
                    opacity,
                    Kind::Unspecified,
                ));
            }

            elements.extend(render_elements_from_surface_tree(
                renderer,
                root,
                location,
                scale,
                opacity,
                Kind::Unspecified,
            ));
        }

        // A client-provided pointer surface is a distinct topmost scene layer.
        // Keep it in the same GLES/Smithay surface-tree path as application
        // content, but place it before the window elements in front-to-back order.
        if let Some((surface, location, _pointer_anchor)) = &self.cursor_surface {
            let cursor_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(location.x) - f64::from(output_origin.0),
                f64::from(location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round();

            let cursor_elements = render_elements_from_surface_tree(
                renderer,
                surface,
                cursor_location,
                scale,
                1.0,
                Kind::Cursor,
            );
            elements.splice(0..0, cursor_elements);
        }

        elements
    }

    /// Returns full identities for every surface in every mapped surface tree.
    ///
    /// Unlike shm_snapshots, this includes surfaces that currently have no
    /// attached SHM buffer and therefore cannot produce a render snapshot.
    pub fn surface_ids(&self) -> Vec<smithay::reexports::wayland_server::backend::ObjectId> {
        let mut surface_ids = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            surface_ids.extend(collect_surface_tree_ids(root));
            for (popup, _) in PopupManager::popups_for_surface(root) {
                surface_ids.extend(collect_surface_tree_ids(popup.wl_surface()));
            }
        }

        if let Some((surface, _, _)) = &self.cursor_surface {
            surface_ids.extend(collect_surface_tree_ids(surface));
        }

        surface_ids
    }

    /// Returns owned SHM snapshots for every mapped surface in tree render order.
    ///
    /// Cursor snapshots are appended last so the GLES scene adapter draws them
    /// above application windows. Output clipping naturally handles monitors
    /// that do not intersect the cursor rectangle.
    pub fn shm_snapshots(&self) -> Vec<SurfaceTreeSnapshot> {
        let mut snapshots = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            // The scene adapter consumes snapshots in vector order. Keep the
            // parent tree first so every popup is composited above its owner.
            snapshots.extend(collect_surface_tree_snapshots(root, toplevel.location));
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                snapshots.extend(collect_surface_tree_snapshots(
                    popup.wl_surface(),
                    popup_origin,
                ));
            }
        }

        if let Some((surface, location, cursor_anchor)) = &self.cursor_surface {
            let mut cursor_snapshots = collect_surface_tree_snapshots(surface, *location);
            for snapshot in &mut cursor_snapshots {
                snapshot.cursor_scale = self.native_cursor_scale;
                snapshot.cursor_anchor = Some(*cursor_anchor);
            }
            snapshots.extend(cursor_snapshots);
        }

        snapshots
    }

    /// Returns retained DMA-BUF snapshots in the same order as SHM surfaces.
    ///
    /// This is the renderer-facing acquisition boundary. The active GLES importer
    /// must validate device-specific format/modifier support before use.
    #[cfg(feature = "drm")]
    pub fn dmabuf_snapshots(&self) -> Vec<surface_tree::SurfaceTreeDmabufSnapshot> {
        let mut snapshots = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            snapshots.extend(surface_tree::collect_surface_tree_dmabuf_snapshots(
                root,
                toplevel.location,
            ));
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                snapshots.extend(surface_tree::collect_surface_tree_dmabuf_snapshots(
                    popup.wl_surface(),
                    popup_origin,
                ));
            }
        }

        if let Some((surface, location, cursor_anchor)) = &self.cursor_surface {
            let mut cursor_snapshots =
                surface_tree::collect_surface_tree_dmabuf_snapshots(surface, *location);
            for snapshot in &mut cursor_snapshots {
                snapshot.is_cursor = true;
                snapshot.cursor_scale = self.native_cursor_scale;
                snapshot.cursor_anchor = Some(*cursor_anchor);
            }
            snapshots.extend(cursor_snapshots);
        }

        snapshots
    }

    /// Returns SHM and DMA-BUF snapshots in one authoritative surface stacking order.
    ///
    /// The renderer must consume this sequence rather than concatenating the
    /// separate SHM and DMA-BUF lists: doing so would move every DMA-BUF surface
    /// above every SHM surface and visibly break Wayland subsurface stacking.
    #[cfg(feature = "drm")]
    pub fn ordered_buffer_snapshots(&self) -> Vec<OrderedSurfaceBufferSnapshot> {
        let mut shm = self
            .shm_snapshots()
            .into_iter()
            .map(|snapshot| (snapshot.surface_id.clone(), snapshot))
            .collect::<HashMap<_, _>>();
        let mut dmabuf = self
            .dmabuf_snapshots()
            .into_iter()
            .map(|snapshot| (snapshot.surface_id.clone(), snapshot))
            .collect::<HashMap<_, _>>();

        self.surface_ids()
            .into_iter()
            .filter_map(|surface_id| {
                if let Some(snapshot) = shm.remove(&surface_id) {
                    Some(OrderedSurfaceBufferSnapshot::Shm(snapshot))
                } else {
                    dmabuf
                        .remove(&surface_id)
                        .map(OrderedSurfaceBufferSnapshot::Dmabuf)
                }
            })
            .collect()
    }
}
