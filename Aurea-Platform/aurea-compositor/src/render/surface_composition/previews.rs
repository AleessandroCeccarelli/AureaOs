// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused surface-composition operations.

use super::super::surface_tree::collect_surface_tree_snapshots;
use smithay::reexports::wayland_server::Resource;
use crate::render::shm_buffer::ShmBufferSnapshot;
use std::sync::Arc;

use super::*;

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
}
