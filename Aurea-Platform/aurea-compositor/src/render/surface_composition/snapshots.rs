// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused surface-composition operations.

use super::super::surface_tree::{collect_surface_tree_ids, collect_surface_tree_snapshots};
#[cfg(feature = "drm")]
use crate::render::OrderedSurfaceBufferSnapshot;
#[cfg(feature = "drm")]
use crate::render::surface_tree;
#[cfg(feature = "drm")]
use std::collections::HashMap;

use super::*;

impl<'a> RenderScene<'a> {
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
