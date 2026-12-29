// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves surface identities to their protocol commit managers.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use crate::{
    WaylandClientId,
    core::surface::{SurfaceBufferCommit, SurfaceCommitHook, WaylandSurfaceId},
};

use super::{SurfaceCommitBufferChange, SurfaceCommitManager};
use crate::core::frame_callback::FrameCallbackBatch;

/// Owner-thread registry for per-surface commit state.
#[derive(Clone, Debug, Default)]
pub(in crate::core) struct SurfaceCommitRegistry {
    managers: HashMap<
        WaylandSurfaceId,
        (
            WaylandClientId,
            Arc<Mutex<SurfaceCommitManager>>,
            Arc<Mutex<Option<Arc<dyn SurfaceCommitHook>>>>,
        ),
    >,
}

impl SurfaceCommitRegistry {
    pub(in crate::core) fn register(
        &mut self,
        id: WaylandSurfaceId,
        client: WaylandClientId,
        manager: Arc<Mutex<SurfaceCommitManager>>,
        hook: Arc<Mutex<Option<Arc<dyn SurfaceCommitHook>>>>,
    ) -> bool {
        if self.managers.contains_key(&id) {
            return false;
        }
        self.managers.insert(id, (client, manager, hook));
        true
    }

    /// Applies a cached snapshot previously retained by a synchronized child.
    /// Missing entries are reported to the caller instead of silently ignored.
    pub(in crate::core) fn apply_cached(
        &self,
        id: &WaylandSurfaceId,
    ) -> Option<(
        SurfaceBufferCommit,
        Option<Arc<dyn SurfaceCommitHook>>,
        u64,
        Vec<FrameCallbackBatch>,
    )> {
        let (_, manager, hook) = self.managers.get(id)?;
        let change = manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .apply_synchronized_cached()?;
        let change = match change {
            SurfaceCommitBufferChange::Attached => SurfaceBufferCommit::Attached,
            SurfaceCommitBufferChange::Detached => SurfaceBufferCommit::Detached,
            SurfaceCommitBufferChange::Unchanged => SurfaceBufferCommit::Unchanged,
        };
        let hook = hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let (generation, batches) = manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_current_frame_callbacks();
        Some((change, hook, generation, batches))
    }

    pub(in crate::core) fn snapshot(
        &self,
        id: &WaylandSurfaceId,
    ) -> Option<super::SurfaceCommitSnapshot> {
        let (_, manager, _) = self.managers.get(id)?;
        Some(
            manager
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .current_snapshot(),
        )
    }

    /// Returns the owner identity together with the currently applicable
    /// snapshot, so downstream lifecycle registries never infer ownership.
    pub(in crate::core) fn snapshot_with_owner(
        &self,
        id: &WaylandSurfaceId,
    ) -> Option<(WaylandClientId, super::SurfaceCommitSnapshot)> {
        let (client, manager, _) = self.managers.get(id)?;
        let snapshot = manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .current_snapshot();
        Some((client.clone(), snapshot))
    }

    pub(in crate::core) fn take_current_frame_callbacks(
        &self,
        id: &WaylandSurfaceId,
    ) -> Option<(u64, Vec<FrameCallbackBatch>)> {
        let Some((_, manager, _)) = self.managers.get(id) else {
            return None;
        };
        Some(
            manager
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take_current_frame_callbacks(),
        )
    }

    pub(in crate::core) fn remove(&mut self, id: &WaylandSurfaceId) -> bool {
        let Some((_, manager, _)) = self.managers.remove(id) else {
            return false;
        };
        manager
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .discard_frame_callbacks();
        true
    }

    pub(in crate::core) fn remove_client(&mut self, client: &WaylandClientId) -> usize {
        let mut removed = 0;
        for (_, (owner, manager, _)) in &self.managers {
            if owner == client {
                removed += manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .discard_frame_callbacks();
            }
        }
        self.managers.retain(|_, (owner, _, _)| owner != client);
        // Return the number of callback registrations released, not merely
        // the number of surface managers removed.
        removed
    }
}
