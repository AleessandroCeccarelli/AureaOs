// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns tablet tool descriptors and per-client publication bookkeeping.

use std::collections::HashMap;
use std::hash::Hash;

use aurea_input::TabletToolMetadata;

use crate::server::tablet::NativeTabletToolId;

use super::{
    tool_descriptor::{tool_wire_descriptor, TabletToolWireDescriptor},
    resource_registry::{TabletResourceRegistry, TabletSeatId},
    TabletClientRegistry,
};

/// Coordinates tool eligibility, protocol descriptors and client publication.
#[derive(Debug)]
pub(crate) struct TabletWaylandManager<ClientKey> {
    tools: HashMap<NativeTabletToolId, TabletToolWireDescriptor>,
    clients: TabletClientRegistry<ClientKey>,
    resources: TabletResourceRegistry<ClientKey>,
}

impl<ClientKey> Default for TabletWaylandManager<ClientKey> {
    fn default() -> Self {
        Self {
            tools: HashMap::new(),
            clients: TabletClientRegistry::default(),
            resources: TabletResourceRegistry::default(),
        }
    }
}

impl<ClientKey: Eq + Hash> TabletWaylandManager<ClientKey> {
    /// Stores metadata only when AureaOS can represent its tool type in tablet-v2.
    pub(crate) fn register_tool(
        &mut self,
        tool: NativeTabletToolId,
        metadata: TabletToolMetadata,
    ) -> bool {
        let Some(descriptor) = tool_wire_descriptor(metadata) else {
            self.remove_tool(tool);
            return false;
        };
        self.tools.insert(tool, descriptor).is_none()
    }

    /// Publishes an already registered tool to one client exactly once.
    pub(crate) fn publish_to_client(
        &mut self,
        client: ClientKey,
        tool: NativeTabletToolId,
    ) -> bool {
        if !self.tools.contains_key(&tool) {
            return false;
        }
        self.clients.publish(client, tool)
    }

    /// Removes a physical tool and every client's publication record.
    pub(crate) fn remove_tool(&mut self, tool: NativeTabletToolId) -> bool {
        let removed = self.tools.remove(&tool).is_some();
        self.clients.unpublish_tool(tool);
        removed
    }

    /// Creates a tablet-seat resource identity owned by one client.
    pub(crate) fn create_client_seat(&mut self, client: ClientKey) -> Option<TabletSeatId> {
        self.resources.create_seat(client)
    }

    /// Destroys a seat only when the requesting client owns it.
    pub(crate) fn destroy_client_seat(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
    ) -> bool {
        self.resources.destroy_seat(client, seat)
    }

    /// Clears tool publication and tablet-seat state on client disconnect.
    pub(crate) fn remove_client(&mut self, client: &ClientKey) -> usize {
        let removed_tools = self.clients.remove_client(client);
        self.resources.remove_client(client);
        removed_tools
    }

    pub(crate) fn descriptor(
        &self,
        tool: &NativeTabletToolId,
    ) -> Option<&TabletToolWireDescriptor> {
        self.tools.get(tool)
    }

    pub(crate) fn is_published(
        &self,
        client: &ClientKey,
        tool: &NativeTabletToolId,
    ) -> bool {
        self.clients.contains(client, tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{InputDeviceId, InputTabletToolType};

    fn tool(device: u64) -> NativeTabletToolId {
        NativeTabletToolId { device: InputDeviceId(device), serial: 10, tool_id: 1 }
    }

    fn metadata(tool_type: InputTabletToolType) -> TabletToolMetadata {
        TabletToolMetadata {
            tool_type,
            hardware_serial: 100,
            hardware_id_wacom: 200,
            has_pressure: true,
            has_tilt: false,
        }
    }

    #[test]
    fn manager_requires_registered_supported_tool_before_publication() {
        let id = tool(1);
        let mut manager = TabletWaylandManager::<u64>::default();
        assert!(!manager.publish_to_client(7, id));
        assert!(manager.register_tool(id, metadata(InputTabletToolType::Pen)));
        assert!(manager.publish_to_client(7, id));
        assert!(!manager.publish_to_client(7, id));
        assert!(manager.is_published(&7, &id));
        assert_eq!(manager.descriptor(&id).unwrap().capabilities, vec![1]);
    }

    #[test]
    fn manager_rejects_unknown_tool_and_cleans_old_publications() {
        let id = tool(2);
        let mut manager = TabletWaylandManager::<u64>::default();
        manager.register_tool(id, metadata(InputTabletToolType::Pen));
        manager.publish_to_client(7, id);
        assert!(!manager.register_tool(id, metadata(InputTabletToolType::Unknown)));
        assert!(manager.descriptor(&id).is_none());
        assert!(!manager.is_published(&7, &id));
    }

    #[test]
    fn manager_removes_client_state_without_affecting_other_clients() {
        let id = tool(3);
        let mut manager = TabletWaylandManager::<u64>::default();
        manager.register_tool(id, metadata(InputTabletToolType::Eraser));
        manager.publish_to_client(7, id);
        manager.publish_to_client(8, id);
        assert_eq!(manager.remove_client(&7), 1);
        assert!(!manager.is_published(&7, &id));
        assert!(manager.is_published(&8, &id));
    }
}
