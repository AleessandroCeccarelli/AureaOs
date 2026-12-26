// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates stable surface identities and subsurface relationships.

use std::collections::HashMap;

use crate::{WaylandClientId, WaylandSurfaceId};

use super::{
    PendingStacking, StackReference, SubsurfaceMode, SubsurfacePosition,
    SubsurfaceRelation, SurfaceTreeError,
};

#[derive(Clone, Debug)]
struct SurfaceNode {
    client: WaylandClientId,
    parent: Option<WaylandSurfaceId>,
    children_bottom_to_top: Vec<WaylandSurfaceId>,
}

/// Protocol-owned surface tree. It stores relationships and pending
/// subsurface metadata; buffer/rendering ownership remains elsewhere.
#[derive(Clone, Debug, Default)]
pub(super) struct SurfaceTreeManager {
    surfaces: HashMap<WaylandSurfaceId, SurfaceNode>,
    relations: HashMap<WaylandSurfaceId, SubsurfaceRelation>,
}

impl SurfaceTreeManager {
    pub(super) fn register_surface(
        &mut self,
        id: WaylandSurfaceId,
        client: WaylandClientId,
    ) -> bool {
        if self.surfaces.contains_key(&id) {
            return false;
        }
        self.surfaces.insert(id, SurfaceNode {
            client,
            parent: None,
            children_bottom_to_top: Vec::new(),
        });
        true
    }

    pub(super) fn can_attach_subsurface(
        &self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
    ) -> Result<(), SurfaceTreeError> {
        if parent == child {
            return Err(SurfaceTreeError::SelfParent);
        }
        let parent_node = self.surfaces.get(parent).ok_or(SurfaceTreeError::UnknownSurface)?;
        let child_node = self.surfaces.get(child).ok_or(SurfaceTreeError::UnknownSurface)?;
        if parent_node.client != child_node.client {
            return Err(SurfaceTreeError::CrossClient);
        }
        if child_node.parent.is_some() {
            return Err(SurfaceTreeError::AlreadyHasParent);
        }
        let mut ancestor = Some(parent.clone());
        while let Some(current) = ancestor {
            if &current == child {
                return Err(SurfaceTreeError::ParentCycle);
            }
            ancestor = self.surfaces.get(&current).and_then(|node| node.parent.clone());
        }
        Ok(())
    }

    pub(super) fn attach_subsurface(
        &mut self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
    ) -> Result<(), SurfaceTreeError> {
        self.can_attach_subsurface(parent, child)?;
        self.surfaces.get_mut(child).expect("validated child").parent = Some(parent.clone());
        let parent_node = self.surfaces.get_mut(parent).expect("validated parent");
        parent_node.children_bottom_to_top.push(child.clone());
        self.relations.insert(
            child.clone(),
            SubsurfaceRelation::new(parent.clone(), child.clone()),
        );
        Ok(())
    }

    pub(super) fn stage_position(
        &mut self,
        child: &WaylandSurfaceId,
        position: SubsurfacePosition,
    ) -> Result<(), SurfaceTreeError> {
        let relation = self.relations.get_mut(child).ok_or(SurfaceTreeError::UnknownSurface)?;
        relation.pending_position = Some(position);
        Ok(())
    }

    pub(super) fn set_mode(
        &mut self,
        child: &WaylandSurfaceId,
        mode: SubsurfaceMode,
    ) -> Result<bool, SurfaceTreeError> {
        let relation = self.relations.get_mut(child).ok_or(SurfaceTreeError::UnknownSurface)?;
        let became_desynchronized = relation.mode == SubsurfaceMode::Synchronized
            && mode == SubsurfaceMode::Desynchronized;
        relation.mode = mode;
        Ok(became_desynchronized)
    }

    pub(super) fn stage_stacking(
        &mut self,
        child: &WaylandSurfaceId,
        reference: StackReference,
        above: bool,
    ) -> Result<(), SurfaceTreeError> {
        let relation = self.relations.get_mut(child).ok_or(SurfaceTreeError::UnknownSurface)?;
        let parent = &relation.parent;
        let parent_node = self.surfaces.get(parent).ok_or(SurfaceTreeError::UnknownSurface)?;

        match &reference {
            StackReference::Parent => {}
            StackReference::Sibling(sibling) => {
                let sibling_node = self.surfaces.get(sibling).ok_or(SurfaceTreeError::UnknownSurface)?;
                if sibling_node.parent.as_ref() != Some(parent) || sibling == child {
                    return Err(SurfaceTreeError::NotSiblingOrParent);
                }
            }
        }
        if !parent_node.children_bottom_to_top.contains(child) {
            return Err(SurfaceTreeError::NotSiblingOrParent);
        }
        relation.pending_stacking = Some(PendingStacking { reference, above });
        Ok(())
    }

    /// Applies position and stacking mutations when this parent commits.
    pub(super) fn apply_parent_state(
        &mut self,
        parent: &WaylandSurfaceId,
    ) -> Result<Vec<WaylandSurfaceId>, SurfaceTreeError> {
        let children = self.surfaces.get(parent)
            .ok_or(SurfaceTreeError::UnknownSurface)?
            .children_bottom_to_top.clone();

        for child in &children {
            if let Some(relation) = self.relations.get_mut(child) {
                if let Some(position) = relation.pending_position.take() {
                    relation.current_position = position;
                }
            }
        }
        for child in &children {
            let pending = self.relations.get_mut(child)
                .and_then(|relation| relation.pending_stacking.take());
            if let Some(pending) = pending {
                self.apply_stacking(parent, child, pending)?;
            }
        }

        // A parent commit applies cached commits for effectively synchronized
        // descendants. The compositor consumes this ordered list on its owner thread.
        let mut applied = Vec::new();
        self.collect_synchronized_commits(parent, false, &mut applied);
        Ok(applied)
    }

    fn collect_synchronized_commits(
        &mut self,
        parent: &WaylandSurfaceId,
        parent_synchronized: bool,
        applied: &mut Vec<WaylandSurfaceId>,
    ) {
        let children = match self.surfaces.get(parent) {
            Some(node) => node.children_bottom_to_top.clone(),
            None => return,
        };
        for child in children {
            let Some(relation) = self.relations.get_mut(&child) else { continue };
            let synchronized = relation.effectively_synchronized(parent_synchronized);
            if synchronized && relation.has_cached_surface_commit {
                relation.has_cached_surface_commit = false;
                applied.push(child.clone());
            }
            self.collect_synchronized_commits(&child, synchronized, applied);
        }
    }

    fn apply_stacking(
        &mut self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
        pending: PendingStacking,
    ) -> Result<(), SurfaceTreeError> {
        let siblings = &mut self.surfaces.get_mut(parent)
            .ok_or(SurfaceTreeError::UnknownSurface)?.children_bottom_to_top;
        let old = siblings.iter().position(|id| id == child)
            .ok_or(SurfaceTreeError::NotSiblingOrParent)?;
        siblings.remove(old);
        let reference_index = match pending.reference {
            StackReference::Parent => None,
            StackReference::Sibling(ref sibling) => Some(
                siblings.iter().position(|id| id == sibling)
                    .ok_or(SurfaceTreeError::NotSiblingOrParent)?
            ),
        };
        let insertion = match (reference_index, pending.above) {
            (None, true) => siblings.len(),
            (None, false) => 0,
            (Some(index), true) => index + 1,
            (Some(index), false) => index,
        };
        siblings.insert(insertion.min(siblings.len()), child.clone());
        Ok(())
    }

    pub(super) fn record_subsurface_commit(
        &mut self,
        child: &WaylandSurfaceId,
        parent_effectively_synchronized: bool,
    ) -> Result<bool, SurfaceTreeError> {
        let relation = self.relations.get_mut(child).ok_or(SurfaceTreeError::UnknownSurface)?;
        let synchronized = relation.effectively_synchronized(parent_effectively_synchronized);
        if synchronized {
            relation.has_cached_surface_commit = true;
        }
        Ok(synchronized)
    }

    pub(super) fn parent_of(&self, child: &WaylandSurfaceId) -> Option<WaylandSurfaceId> {
        self.relations.get(child).map(|relation| relation.parent.clone())
    }

    pub(super) fn position(&self, child: &WaylandSurfaceId) -> Option<SubsurfacePosition> {
        self.relations.get(child).map(|relation| relation.current_position)
    }

    pub(super) fn stacking_order(
        &self,
        parent: &WaylandSurfaceId,
    ) -> Option<&[WaylandSurfaceId]> {
        self.surfaces.get(parent).map(|node| node.children_bottom_to_top.as_slice())
    }

    /// Removes one surface identity and detaches its direct children.
    ///
    /// Child wl_surface resources remain independently alive, but their
    /// subsurface relationship is invalidated and their content is hidden
    /// until a new valid role lifecycle is established.
    pub(super) fn remove_surface(&mut self, id: &WaylandSurfaceId) {
        let Some(node) = self.surfaces.remove(id) else { return };

        if let Some(parent) = node.parent {
            if let Some(parent_node) = self.surfaces.get_mut(&parent) {
                parent_node.children_bottom_to_top.retain(|child| child != id);
            }
        }

        for child in node.children_bottom_to_top {
            if let Some(child_node) = self.surfaces.get_mut(&child) {
                child_node.parent = None;
            }
            self.relations.remove(&child);
        }
        self.relations.remove(id);
    }

    /// Removes every surface owned by a disconnected client.
    ///
    /// Relationships cannot cross client boundaries, so deleting the
    /// client's nodes also removes every relation involving that client.
    pub(super) fn remove_client(&mut self, client: &WaylandClientId) -> usize {
        let removed: Vec<_> = self.surfaces.iter()
            .filter_map(|(id, node)| (&node.client == client).then_some(id.clone()))
            .collect();

        for id in &removed {
            self.remove_surface(id);
        }

        removed.len()
    }

    /// Removes the subsurface role association while retaining the wl_surface.
    pub(super) fn remove_subsurface(&mut self, child: &WaylandSurfaceId) -> bool {
        let Some(relation) = self.relations.remove(child) else { return false };
        if let Some(parent) = self.surfaces.get_mut(&relation.parent) {
            parent.children_bottom_to_top.retain(|surface| surface != child);
        }
        if let Some(node) = self.surfaces.get_mut(child) {
            node.parent = None;
        }
        true
    }
}
