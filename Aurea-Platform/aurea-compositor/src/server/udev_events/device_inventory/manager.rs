// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates discovery inventory and deferred device reconciliation.

use std::path::PathBuf;
use smithay::backend::drm::DrmNode;

use super::{change_queue::DeviceChangeQueue, entry::DiscoveredDevice};

#[derive(Debug, Default)]
pub(super) struct DeviceInventoryManager {
    discovered: Vec<DiscoveredDevice>,
    changes: DeviceChangeQueue,
}

impl DeviceInventoryManager {
    pub(super) fn register(&mut self, node: DrmNode, path: PathBuf) -> bool {
        if self.discovered.iter().any(|entry| entry.node() == node) {
            return false;
        }
        self.discovered.push(DiscoveredDevice::new(node, path));
        true
    }

    pub(super) fn contains(&self, node: DrmNode) -> bool {
        self.discovered.iter().any(|entry| entry.node() == node)
    }

    pub(super) fn path(&self, node: DrmNode) -> Option<&std::path::Path> {
        self.discovered.iter().find(|entry| entry.node() == node).map(DiscoveredDevice::path)
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (DrmNode, &std::path::Path)> {
        self.discovered.iter().map(|entry| (entry.node(), entry.path()))
    }

    pub(super) fn snapshot(&self) -> Vec<(DrmNode, PathBuf)> {
        self.discovered.iter().cloned().map(DiscoveredDevice::into_parts).collect()
    }

    pub(super) fn len(&self) -> usize {
        self.discovered.len()
    }

    pub(super) fn remove(&mut self, node: DrmNode) -> Option<PathBuf> {
        self.discovered.iter().position(|entry| entry.node() == node)
            .map(|index| self.discovered.remove(index).into_parts().1)
    }

    pub(super) fn queue_change(&mut self, node: DrmNode) {
        self.changes.push(node);
    }

    pub(super) fn forget_change(&mut self, node: DrmNode) {
        self.changes.remove(node);
    }

    pub(super) fn take_changes(&mut self) -> Vec<DrmNode> {
        self.changes.take()
    }

    pub(super) fn replace_changes(&mut self, pending: Vec<DrmNode>) {
        self.changes.replace(pending);
    }

    pub(super) fn has_pending_changes(&self) -> bool {
        !self.changes.is_empty()
    }
}
