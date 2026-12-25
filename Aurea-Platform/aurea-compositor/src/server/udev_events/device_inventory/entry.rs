// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One discovered DRM device and its Udev path.

use std::path::PathBuf;
use smithay::backend::drm::DrmNode;

/// Discovery record. It does not own an opened DRM descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DiscoveredDevice {
    node: DrmNode,
    path: PathBuf,
}

impl DiscoveredDevice {
    pub(super) const fn new(node: DrmNode, path: PathBuf) -> Self {
        Self { node, path }
    }

    pub(super) const fn node(&self) -> DrmNode {
        self.node
    }

    pub(super) fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub(super) fn into_parts(self) -> (DrmNode, PathBuf) {
        (self.node, self.path)
    }
}
