// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deduplicated queue of discovered devices requiring reconciliation.

use smithay::backend::drm::DrmNode;

#[derive(Debug, Default)]
pub(super) struct DeviceChangeQueue {
    pending: Vec<DrmNode>,
}

impl DeviceChangeQueue {
    pub(super) fn push(&mut self, node: DrmNode) {
        if !self.pending.contains(&node) {
            self.pending.push(node);
        }
    }

    pub(super) fn remove(&mut self, node: DrmNode) {
        self.pending.retain(|known| *known != node);
    }

    pub(super) fn take(&mut self) -> Vec<DrmNode> {
        std::mem::take(&mut self.pending)
    }

    pub(super) fn replace(&mut self, pending: Vec<DrmNode>) {
        self.pending = pending;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}
