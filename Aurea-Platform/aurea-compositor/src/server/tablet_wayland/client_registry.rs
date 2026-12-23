// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-client tablet publication bookkeeping.
//!
//! This registry is transport-agnostic: the Wayland adapter supplies its
//! client key and owns the actual protocol resources.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use super::tool_descriptor::TabletToolWireDescriptor;
use crate::server::tablet::NativeTabletToolId;

/// Tracks which physical tools have been published to each client.
#[derive(Debug)]
pub(crate) struct TabletClientRegistry<ClientKey> {
    clients: HashMap<ClientKey, HashSet<NativeTabletToolId>>,
}

impl<ClientKey> Default for TabletClientRegistry<ClientKey> {
    fn default() -> Self {
        Self { clients: HashMap::new() }
    }
}

impl<ClientKey: Eq + Hash> TabletClientRegistry<ClientKey> {
    /// Adds one tool to a client's published set.
    pub(crate) fn publish(
        &mut self,
        client: ClientKey,
        tool: NativeTabletToolId,
    ) -> bool {
        self.clients.entry(client).or_default().insert(tool)
    }

    /// Removes one tool from every client that had received it.
    pub(crate) fn unpublish_tool(&mut self, tool: NativeTabletToolId) -> usize {
        let mut removed = 0;
        self.clients.retain(|_, tools| {
            if tools.remove(&tool) {
                removed += 1;
            }
            !tools.is_empty()
        });
        removed
    }

    /// Removes all publication state for a disconnected client.
    pub(crate) fn remove_client(&mut self, client: &ClientKey) -> usize {
        self.clients.remove(client).map_or(0, |tools| tools.len())
    }

    /// Returns whether a client has already received a tool.
    pub(crate) fn contains(&self, client: &ClientKey, tool: &NativeTabletToolId) -> bool {
        self.clients.get(client).is_some_and(|tools| tools.contains(tool))
    }

    /// Number of tools currently published to one client.
    pub(crate) fn tool_count(&self, client: &ClientKey) -> usize {
        self.clients.get(client).map_or(0, HashSet::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::InputDeviceId;

    fn tool(device: u64, serial: u64) -> NativeTabletToolId {
        NativeTabletToolId { device: InputDeviceId(device), serial, tool_id: 1 }
    }

    #[test]
    fn publication_is_idempotent_and_client_scoped() {
        let first = tool(1, 10);
        let second = tool(2, 20);
        let mut registry = TabletClientRegistry::default();
        assert!(registry.publish(100_u64, first));
        assert!(!registry.publish(100_u64, first));
        assert!(registry.publish(200_u64, first));
        assert!(registry.publish(100_u64, second));
        assert_eq!(registry.tool_count(&100), 2);
        assert_eq!(registry.tool_count(&200), 1);
        assert!(registry.contains(&200, &first));
    }

    #[test]
    fn tool_removal_cleans_every_client_and_keeps_other_tools() {
        let first = tool(1, 10);
        let second = tool(2, 20);
        let mut registry = TabletClientRegistry::default();
        registry.publish(100_u64, first);
        registry.publish(100_u64, second);
        registry.publish(200_u64, first);
        assert_eq!(registry.unpublish_tool(first), 2);
        assert!(!registry.contains(&100, &first));
        assert!(registry.contains(&100, &second));
        assert_eq!(registry.tool_count(&200), 0);
    }

    #[test]
    fn client_disconnect_removes_only_its_publications() {
        let first = tool(1, 10);
        let mut registry = TabletClientRegistry::default();
        registry.publish(100_u64, first);
        registry.publish(200_u64, first);
        assert_eq!(registry.remove_client(&100), 1);
        assert!(!registry.contains(&100, &first));
        assert!(registry.contains(&200, &first));
    }
}
