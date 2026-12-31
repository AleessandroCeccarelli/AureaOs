// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Produce scene nodes for mapped toplevel windows.

use std::collections::HashSet;

use aurea_wayland::{SurfaceTreeChild, WaylandCoreState, WaylandSurfaceId};

use crate::{
    scene::{
        MAX_SCENE_NODES, SceneBuilder, SceneError, SceneLayer, SceneNode, SceneOpacity, SceneRect,
    },
    service::window_bridge::WindowBridge,
};

/// Stateless adapter from current service snapshots to neutral scene inputs.
pub(super) struct SceneProducer;

impl SceneProducer {
    pub(super) fn mapped_windows(
        windows: &WindowBridge<WaylandSurfaceId>,
        wayland: &WaylandCoreState,
    ) -> Result<SceneBuilder, SceneError> {
        let snapshots = windows.windowing().snapshot();
        let mut builder = SceneBuilder::new();
        let mut next_order = 0_u64;
        let mut visited = HashSet::new();

        for window in snapshots {
            let Some(surface) = windows.surface_of(window.id).cloned() else {
                continue;
            };
            let Some(commit) = wayland.committed_surface_snapshot(&surface) else {
                continue;
            };
            if commit.buffer().is_none() {
                continue;
            }

            let geometry = window.geometry;
            let bounds = SceneRect::new(
                geometry.x,
                geometry.y,
                geometry.size.width,
                geometry.size.height,
            )
            .ok_or(SceneError::InvalidGeometry)?;

            builder.push(SceneNode::new(
                surface.clone(),
                Some(window.id),
                commit.generation(),
                commit.buffer_offset(),
                commit.buffer_scale(),
                commit.buffer_transform(),
                bounds,
                None,
                SceneLayer::Window,
                take_order(&mut next_order)?,
                SceneOpacity::OPAQUE,
            ))?;

            visited.insert(surface.clone());
            append_descendants(
                &mut builder,
                wayland,
                surface,
                (bounds.x(), bounds.y()),
                &mut next_order,
                &mut visited,
            )?;
        }

        Ok(builder)
    }
}

fn append_descendants(
    builder: &mut SceneBuilder,
    wayland: &WaylandCoreState,
    root: WaylandSurfaceId,
    root_origin: (i32, i32),
    next_order: &mut u64,
    visited: &mut HashSet<WaylandSurfaceId>,
) -> Result<(), SceneError> {
    let mut pending = Vec::new();
    push_children(wayland, &root, root_origin, &mut pending)?;

    while let Some((child, origin)) = pending.pop() {
        if visited.len() >= MAX_SCENE_NODES {
            return Err(SceneError::TooManyNodes);
        }
        if !visited.insert(child.clone()) {
            return Err(SceneError::DuplicateSurface);
        }

        let commit = wayland.committed_surface_snapshot(&child);
        if let Some(commit) = commit.as_ref()
            && let Some((width, height)) = commit.logical_size()
        {
            let bounds = SceneRect::new(origin.0, origin.1, width, height)
                .ok_or(SceneError::InvalidGeometry)?;
            builder.push(SceneNode::new(
                child.clone(),
                None,
                commit.generation(),
                commit.buffer_offset(),
                commit.buffer_scale(),
                commit.buffer_transform(),
                bounds,
                None,
                SceneLayer::Window,
                take_order(next_order)?,
                SceneOpacity::OPAQUE,
            ))?;
        }

        push_children(wayland, &child, origin, &mut pending)?;
    }

    Ok(())
}

fn push_children(
    wayland: &WaylandCoreState,
    parent: &WaylandSurfaceId,
    parent_origin: (i32, i32),
    pending: &mut Vec<(WaylandSurfaceId, (i32, i32))>,
) -> Result<(), SceneError> {
    if let Some(tree) = wayland.surface_tree_snapshot(parent) {
        // Reverse insertion makes the first bottom-to-top child the next one
        // removed from the stack. Its complete subtree is emitted before its
        // next sibling, preserving the active tree's committed order.
        for child in tree.children_bottom_to_top().iter().rev() {
            if pending.len() >= MAX_SCENE_NODES {
                return Err(SceneError::TooManyNodes);
            }
            let origin = child_origin(parent_origin, child)?;
            pending.push((child.surface().clone(), origin));
        }
    }
    Ok(())
}

fn child_origin(
    parent_origin: (i32, i32),
    child: &SurfaceTreeChild,
) -> Result<(i32, i32), SceneError> {
    let (x, y) = child.position();
    Ok((
        parent_origin
            .0
            .checked_add(x)
            .ok_or(SceneError::InvalidGeometry)?,
        parent_origin
            .1
            .checked_add(y)
            .ok_or(SceneError::InvalidGeometry)?,
    ))
}

fn take_order(next_order: &mut u64) -> Result<u64, SceneError> {
    let current = *next_order;
    *next_order = current.checked_add(1).ok_or(SceneError::TooManyNodes)?;
    Ok(current)
}
