// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates stable surface identities and subsurface relationships.

use std::collections::HashMap;

use crate::{WaylandClientId, WaylandSurfaceId};

use super::{
    PendingStacking, StackReference, SubsurfaceMode, SubsurfacePosition, SubsurfaceRelation,
    SurfaceTreeError,
};

#[derive(Clone, Debug)]
struct SurfaceNode {
    client: WaylandClientId,
    parent: Option<WaylandSurfaceId>,
    children_bottom_to_top: Vec<WaylandSurfaceId>,
}

/// Protocol-owned surface tree. Pending relations are deliberately separate
/// from the active tree until the parent's next commit.
#[derive(Clone, Debug, Default)]
pub(in crate::core) struct SurfaceTreeManager {
    surfaces: HashMap<WaylandSurfaceId, SurfaceNode>,
    relations: HashMap<WaylandSurfaceId, SubsurfaceRelation>,
    pending_relations: HashMap<WaylandSurfaceId, SubsurfaceRelation>,
    pending_relation_order: Vec<WaylandSurfaceId>,
}

impl SurfaceTreeManager {
    pub(in crate::core) fn register_surface(
        &mut self,
        id: WaylandSurfaceId,
        client: WaylandClientId,
    ) -> bool {
        if self.surfaces.contains_key(&id) {
            return false;
        }
        self.surfaces.insert(
            id,
            SurfaceNode {
                client,
                parent: None,
                children_bottom_to_top: Vec::new(),
            },
        );
        true
    }

    pub(in crate::core) fn can_attach_subsurface(
        &self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
    ) -> Result<(), SurfaceTreeError> {
        if parent == child {
            return Err(SurfaceTreeError::SelfParent);
        }
        let p = self
            .surfaces
            .get(parent)
            .ok_or(SurfaceTreeError::UnknownSurface)?;
        let c = self
            .surfaces
            .get(child)
            .ok_or(SurfaceTreeError::UnknownSurface)?;
        if p.client != c.client {
            return Err(SurfaceTreeError::CrossClient);
        }
        if c.parent.is_some()
            || self.relations.contains_key(child)
            || self.pending_relations.contains_key(child)
        {
            return Err(SurfaceTreeError::AlreadyHasParent);
        }
        let mut ancestor = Some(parent.clone());
        while let Some(current) = ancestor {
            if &current == child {
                return Err(SurfaceTreeError::ParentCycle);
            }
            ancestor = self
                .relations
                .get(&current)
                .or_else(|| self.pending_relations.get(&current))
                .map(|relation| relation.parent.clone())
                .or_else(|| {
                    self.surfaces
                        .get(&current)
                        .and_then(|node| node.parent.clone())
                });
        }
        Ok(())
    }

    /// Reserves a role relationship. It is not part of the visible tree until
    /// apply_parent_state() processes the parent's commit.
    pub(in crate::core) fn attach_subsurface(
        &mut self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
    ) -> Result<(), SurfaceTreeError> {
        self.can_attach_subsurface(parent, child)?;
        self.pending_relations.insert(
            child.clone(),
            SubsurfaceRelation::new(parent.clone(), child.clone()),
        );
        self.pending_relation_order.push(child.clone());
        Ok(())
    }

    fn relation_mut(&mut self, child: &WaylandSurfaceId) -> Option<&mut SubsurfaceRelation> {
        if self.relations.contains_key(child) {
            self.relations.get_mut(child)
        } else {
            self.pending_relations.get_mut(child)
        }
    }

    pub(in crate::core) fn stage_position(
        &mut self,
        child: &WaylandSurfaceId,
        position: SubsurfacePosition,
    ) -> Result<(), SurfaceTreeError> {
        self.relation_mut(child)
            .ok_or(SurfaceTreeError::UnknownSurface)?
            .pending_position = Some(position);
        Ok(())
    }

    /// Changes the requested mode immediately. Returns true when a cached
    /// child commit becomes independently applicable and must be flushed now.
    pub(in crate::core) fn set_mode(
        &mut self,
        child: &WaylandSurfaceId,
        mode: SubsurfaceMode,
    ) -> Result<bool, SurfaceTreeError> {
        let changed = {
            let relation = self
                .relation_mut(child)
                .ok_or(SurfaceTreeError::UnknownSurface)?;
            let changed = relation.mode != mode;
            relation.mode = mode;
            changed
        };
        if !changed
            || mode != SubsurfaceMode::Desynchronized
            || !self.relations.contains_key(child)
            || self.is_effectively_synchronized(child)?
        {
            return Ok(false);
        }

        // A desynchronized child may have no cached commit of its own
        // while one or more synchronized descendants do. Signal a subtree
        // flush if any cached generation exists below this boundary.
        let flush = self.has_cached_commit_in_subtree(child);
        if let Some(relation) = self.relations.get_mut(child) {
            relation.has_cached_surface_commit = false;
        }
        Ok(flush)
    }

    fn has_cached_commit_in_subtree(&self, parent: &WaylandSurfaceId) -> bool {
        if self
            .relations
            .get(parent)
            .or_else(|| self.pending_relations.get(parent))
            .is_some_and(|relation| relation.has_cached_surface_commit)
        {
            return true;
        }

        let Some(node) = self.surfaces.get(parent) else {
            return false;
        };
        if node
            .children_bottom_to_top
            .iter()
            .any(|child| self.has_cached_commit_in_subtree(child))
        {
            return true;
        }

        // A newly-created subsurface is not in the active child list until
        // this parent's next commit, but it can already have cached commits.
        self.pending_relation_order
            .iter()
            .filter(|child| {
                self.pending_relations
                    .get(*child)
                    .is_some_and(|relation| &relation.parent == parent)
            })
            .any(|child| self.has_cached_commit_in_subtree(child))
    }

    pub(in crate::core) fn stage_stacking(
        &mut self,
        child: &WaylandSurfaceId,
        reference: StackReference,
        above: bool,
    ) -> Result<(), SurfaceTreeError> {
        let relation = self
            .relations
            .get(child)
            .or_else(|| self.pending_relations.get(child))
            .ok_or(SurfaceTreeError::UnknownSurface)?;
        let parent = relation.parent.clone();
        match &reference {
            StackReference::Parent => {}
            StackReference::Sibling(sibling) => {
                let sibling_parent = self
                    .relations
                    .get(sibling)
                    .or_else(|| self.pending_relations.get(sibling))
                    .map(|r| &r.parent);
                if sibling == child || sibling_parent != Some(&parent) {
                    return Err(SurfaceTreeError::NotSiblingOrParent);
                }
            }
        }
        self.relation_mut(child)
            .expect("validated relation")
            .pending_stacking = Some(PendingStacking { reference, above });
        Ok(())
    }

    /// Activates newly-created relations and applies parent-double-buffered
    /// position/stacking state at this parent's commit boundary.
    pub(in crate::core) fn apply_parent_state(
        &mut self,
        parent: &WaylandSurfaceId,
    ) -> Result<Vec<WaylandSurfaceId>, SurfaceTreeError> {
        if !self.surfaces.contains_key(parent) {
            return Err(SurfaceTreeError::UnknownSurface);
        }

        // Preserve get_subsurface request order: it defines the initial
        // bottom-to-top stacking order for children activated by this commit.
        let activating: Vec<_> = self
            .pending_relation_order
            .iter()
            .filter(|child| {
                self.pending_relations
                    .get(*child)
                    .is_some_and(|relation| &relation.parent == parent)
            })
            .cloned()
            .collect();
        for child in activating {
            self.pending_relation_order
                .retain(|pending| pending != &child);
            let relation = self
                .pending_relations
                .remove(&child)
                .expect("collected pending relation");
            self.surfaces
                .get_mut(&child)
                .ok_or(SurfaceTreeError::UnknownSurface)?
                .parent = Some(parent.clone());
            self.surfaces
                .get_mut(parent)
                .expect("validated parent")
                .children_bottom_to_top
                .push(child.clone());
            self.relations.insert(child, relation);
        }

        let children = self
            .surfaces
            .get(parent)
            .expect("validated parent")
            .children_bottom_to_top
            .clone();
        for child in &children {
            if let Some(position) = self
                .relations
                .get_mut(child)
                .and_then(|r| r.pending_position.take())
            {
                self.relations
                    .get_mut(child)
                    .expect("relation exists")
                    .current_position = position;
            }
        }
        for child in &children {
            let pending = self
                .relations
                .get_mut(child)
                .and_then(|r| r.pending_stacking.take());
            if let Some(pending) = pending {
                self.apply_stacking(parent, child, pending)?;
            }
        }

        let mut applied = Vec::new();
        self.collect_cached_commits(parent, false, &mut applied);
        Ok(applied)
    }

    fn collect_cached_commits(
        &mut self,
        parent: &WaylandSurfaceId,
        parent_sync: bool,
        applied: &mut Vec<WaylandSurfaceId>,
    ) {
        let children = match self.surfaces.get(parent) {
            Some(node) => node.children_bottom_to_top.clone(),
            None => return,
        };
        for child in children {
            let synchronized = {
                let Some(relation) = self.relations.get_mut(&child) else {
                    continue;
                };
                let synchronized = relation.effectively_synchronized(parent_sync);
                if synchronized && relation.has_cached_surface_commit {
                    relation.has_cached_surface_commit = false;
                    applied.push(child.clone());
                }
                synchronized
            };
            // A desynchronized boundary does not release its descendants'
            // synchronized commits merely because an ancestor committed.
            self.collect_cached_commits(&child, synchronized, applied);
        }
    }

    fn apply_stacking(
        &mut self,
        parent: &WaylandSurfaceId,
        child: &WaylandSurfaceId,
        pending: PendingStacking,
    ) -> Result<(), SurfaceTreeError> {
        let siblings = &mut self
            .surfaces
            .get_mut(parent)
            .ok_or(SurfaceTreeError::UnknownSurface)?
            .children_bottom_to_top;
        let old = siblings
            .iter()
            .position(|id| id == child)
            .ok_or(SurfaceTreeError::NotSiblingOrParent)?;

        // A sibling may be destroyed after this request was staged but before
        // the parent's commit applies it. In that case the request is stale:
        // preserve the existing order and, importantly, do not remove the child.
        let reference_index = match &pending.reference {
            StackReference::Parent => None,
            StackReference::Sibling(sibling) => {
                let Some(index) = siblings.iter().position(|id| id == sibling) else {
                    return Ok(());
                };
                Some(index)
            }
        };

        // Compute the final insertion point against the original list, then
        // account for the child removal. No mutation occurs until validation
        // has completed, so a stale reference cannot partially corrupt order.
        let insertion_before_removal = match (reference_index, pending.above) {
            (None, true) => siblings.len(),
            (None, false) => 0,
            (Some(index), true) => index + 1,
            (Some(index), false) => index,
        };
        let insertion = insertion_before_removal - usize::from(insertion_before_removal > old);
        siblings.remove(old);
        siblings.insert(insertion.min(siblings.len()), child.clone());
        Ok(())
    }

    /// Records a child commit and reports whether its content is held by
    /// synchronized ancestry. The caller must not apply a held commit until
    /// the first ancestor commit that releases that synchronization boundary.
    pub(in crate::core) fn record_subsurface_commit(
        &mut self,
        child: &WaylandSurfaceId,
    ) -> Result<bool, SurfaceTreeError> {
        let synchronized = self.is_effectively_synchronized(child)?;
        if synchronized {
            let relation = if self.relations.contains_key(child) {
                self.relations.get_mut(child)
            } else {
                self.pending_relations.get_mut(child)
            }
            .ok_or(SurfaceTreeError::UnknownSurface)?;
            relation.has_cached_surface_commit = true;
        }
        Ok(synchronized)
    }

    /// Resolves inherited synchronization from the surface's complete
    /// ancestry. A root surface is never synchronized by a parent.
    pub(in crate::core) fn is_effectively_synchronized(
        &self,
        surface: &WaylandSurfaceId,
    ) -> Result<bool, SurfaceTreeError> {
        let mut current = surface.clone();
        let mut inherited = false;
        loop {
            let relation = self
                .relations
                .get(&current)
                .or_else(|| self.pending_relations.get(&current));
            let Some(relation) = relation else {
                if self.surfaces.contains_key(&current) {
                    return Ok(inherited);
                }
                return Err(SurfaceTreeError::UnknownSurface);
            };
            inherited = inherited || relation.mode == SubsurfaceMode::Synchronized;
            current = relation.parent.clone();
        }
    }

    /// Returns true only while this exact child/parent relation is registered.
    /// A removed endpoint makes the corresponding wl_subsurface resource inert.
    pub(in crate::core) fn is_subsurface_live(
        &self,
        child: &WaylandSurfaceId,
        parent: &WaylandSurfaceId,
    ) -> bool {
        self.relations
            .get(child)
            .or_else(|| self.pending_relations.get(child))
            .is_some_and(|relation| &relation.parent == parent)
    }

    pub(in crate::core) fn parent_of(&self, child: &WaylandSurfaceId) -> Option<WaylandSurfaceId> {
        self.relations
            .get(child)
            .or_else(|| self.pending_relations.get(child))
            .map(|r| r.parent.clone())
    }

    pub(in crate::core) fn position(&self, child: &WaylandSurfaceId) -> Option<SubsurfacePosition> {
        self.relations.get(child).map(|r| r.current_position)
    }

    /// Captures the active parent/child order and committed child positions for one surface.
    /// Pending subsurface relationships and pending position/stacking requests are excluded.
    pub(in crate::core) fn snapshot(
        &self,
        surface: &WaylandSurfaceId,
    ) -> Option<super::SurfaceTreeSnapshot> {
        let node = self.surfaces.get(surface)?;
        let children = node
            .children_bottom_to_top
            .iter()
            .filter_map(|child| {
                let relation = self.relations.get(child)?;
                Some(super::SurfaceTreeChild {
                    surface: child.clone(),
                    x: relation.current_position.x,
                    y: relation.current_position.y,
                })
            })
            .collect();
        Some(super::SurfaceTreeSnapshot {
            parent: node.parent.clone(),
            children_bottom_to_top: children,
        })
    }

    pub(in crate::core) fn stacking_order(
        &self,
        parent: &WaylandSurfaceId,
    ) -> Option<&[WaylandSurfaceId]> {
        self.surfaces
            .get(parent)
            .map(|node| node.children_bottom_to_top.as_slice())
    }

    /// Removes one surface and returns cached commits that became independently
    /// applicable because their synchronization ancestry was removed.
    pub(in crate::core) fn remove_surface(
        &mut self,
        id: &WaylandSurfaceId,
    ) -> Vec<WaylandSurfaceId> {
        let Some(node) = self.surfaces.remove(id) else {
            return Vec::new();
        };
        if let Some(parent) = node.parent {
            if let Some(parent_node) = self.surfaces.get_mut(&parent) {
                parent_node
                    .children_bottom_to_top
                    .retain(|child| child != id);
            }
        }

        let pending_children: Vec<_> = self
            .pending_relation_order
            .iter()
            .filter(|child| {
                self.pending_relations
                    .get(*child)
                    .is_some_and(|relation| &relation.parent == id)
            })
            .cloned()
            .collect();

        let mut orphaned = Vec::new();
        for child in &node.children_bottom_to_top {
            if let Some(relation) = self.relations.remove(child) {
                if relation.has_cached_surface_commit {
                    orphaned.push(child.clone());
                }
            }
            if let Some(child_node) = self.surfaces.get_mut(child) {
                child_node.parent = None;
            }
        }
        for child in &pending_children {
            if self
                .pending_relations
                .remove(child)
                .is_some_and(|relation| relation.has_cached_surface_commit)
            {
                orphaned.push(child.clone());
            }
        }

        self.relations.remove(id);
        self.pending_relations.remove(id);
        self.pending_relations
            .retain(|child, relation| child != id && &relation.parent != id);
        self.pending_relation_order
            .retain(|child| child != id && self.pending_relations.contains_key(child));

        // Removing the parent may also remove inherited synchronization from
        // deeper descendants. Promote only snapshots whose effective
        // synchronization has actually ended; synchronized descendants remain
        // cached behind their surviving parent boundary.
        for child in node
            .children_bottom_to_top
            .iter()
            .chain(pending_children.iter())
        {
            self.collect_orphaned_cached_commits(child, false, &mut orphaned);
        }
        orphaned
    }

    fn collect_orphaned_cached_commits(
        &mut self,
        parent: &WaylandSurfaceId,
        parent_sync: bool,
        orphaned: &mut Vec<WaylandSurfaceId>,
    ) {
        let mut children = self
            .surfaces
            .get(parent)
            .map(|node| node.children_bottom_to_top.clone())
            .unwrap_or_default();
        children.extend(
            self.pending_relation_order
                .iter()
                .filter(|child| {
                    self.pending_relations
                        .get(*child)
                        .is_some_and(|relation| &relation.parent == parent)
                })
                .cloned(),
        );

        for child in children {
            let synchronized = {
                let relation = if self.relations.contains_key(&child) {
                    self.relations.get_mut(&child)
                } else {
                    self.pending_relations.get_mut(&child)
                };
                let Some(relation) = relation else {
                    continue;
                };
                let synchronized = relation.effectively_synchronized(parent_sync);
                if !synchronized && relation.has_cached_surface_commit {
                    relation.has_cached_surface_commit = false;
                    orphaned.push(child.clone());
                }
                synchronized
            };
            self.collect_orphaned_cached_commits(&child, synchronized, orphaned);
        }
    }

    pub(in crate::core) fn remove_client(&mut self, client: &WaylandClientId) -> usize {
        let removed: Vec<_> = self
            .surfaces
            .iter()
            .filter_map(|(id, node)| (&node.client == client).then_some(id.clone()))
            .collect();
        for id in &removed {
            self.remove_surface(id);
        }
        removed.len()
    }

    /// Removes one subsurface relation and returns cached commits that are
    /// no longer held by synchronized ancestry.
    pub(in crate::core) fn remove_subsurface(
        &mut self,
        child: &WaylandSurfaceId,
    ) -> Vec<WaylandSurfaceId> {
        let relation = if let Some(relation) = self.pending_relations.remove(child) {
            self.pending_relation_order
                .retain(|pending| pending != child);
            relation
        } else if let Some(relation) = self.relations.remove(child) {
            if let Some(parent) = self.surfaces.get_mut(&relation.parent) {
                parent
                    .children_bottom_to_top
                    .retain(|surface| surface != child);
            }
            relation
        } else {
            return Vec::new();
        };

        if let Some(node) = self.surfaces.get_mut(child) {
            node.parent = None;
        }

        let mut orphaned = Vec::new();
        if relation.has_cached_surface_commit {
            orphaned.push(child.clone());
        }
        self.collect_orphaned_cached_commits(child, false, &mut orphaned);
        orphaned
    }
}
