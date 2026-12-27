// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves surface identities to their protocol commit managers.

use std::{collections::HashMap, sync::{Arc, Mutex}};

use crate::{WaylandClientId, core::surface::WaylandSurfaceId};

use super::SurfaceCommitManager;

/// Owner-thread registry for per-surface commit state.
#[derive(Clone, Debug, Default)]
pub(super) struct SurfaceCommitRegistry {
    managers: HashMap<WaylandSurfaceId, (WaylandClientId, Arc<Mutex<SurfaceCommitManager>>)>,
}

impl SurfaceCommitRegistry {
    pub(super) fn register(
        &mut self,
        id: WaylandSurfaceId,
        client: WaylandClientId,
        manager: Arc<Mutex<SurfaceCommitManager>>,
    ) -> bool {
        if self.managers.contains_key(&id) {
            return false;
        }
        self.managers.insert(id, (client, manager));
        true
    }

    /// Applies a cached snapshot previously retained by a synchronized child.
    /// Missing entries are reported to the caller instead of silently ignored.
    pub(super) fn apply_cached(&self, id: &WaylandSurfaceId) -> bool {
        let Some((_, manager)) = self.managers.get(id) else {
            return false;
        };
        manager.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .apply_synchronized_cached()
    }

    pub(super) fn remove(&mut self, id: &WaylandSurfaceId) -> bool {
        self.managers.remove(id).is_some()
    }

    pub(super) fn remove_client(&mut self, client: &WaylandClientId) -> usize {
        let before = self.managers.len();
        self.managers.retain(|_, (owner, _)| owner != client);
        before - self.managers.len()
    }

    pub(super) fn remove_many<'a>(
        &mut self,
        ids: impl IntoIterator<Item = &'a WaylandSurfaceId>,
    ) {
        for id in ids {
            self.managers.remove(id);
        }
    }
}
