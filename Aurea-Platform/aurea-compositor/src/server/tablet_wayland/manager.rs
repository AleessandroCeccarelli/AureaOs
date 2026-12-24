// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns tablet tool descriptors and per-client publication bookkeeping.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use aurea_desktop_api::input::InputDeviceId;
use aurea_input::TabletToolMetadata;

use crate::server::tablet::NativeTabletToolId;

use super::{
    resource_registry::{TabletResourceRegistry, TabletSeatId},
    tool_descriptor::{TabletToolWireDescriptor, tool_wire_descriptor},
};

/// One client-seat notification produced by a physical tool lifecycle change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TabletToolPublication<ClientKey> {
    Added {
        client: ClientKey,
        seat: TabletSeatId,
        tool: NativeTabletToolId,
        descriptor: TabletToolWireDescriptor,
    },
    Removed {
        client: ClientKey,
        seat: TabletSeatId,
        tool: NativeTabletToolId,
    },
}

/// One client-seat notification produced by a physical pad lifecycle change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TabletPadPublication<ClientKey> {
    Added {
        client: ClientKey,
        seat: TabletSeatId,
        device: InputDeviceId,
        descriptor: Option<super::pad_descriptor::TabletPadWireDescriptor>,
    },
    Removed {
        client: ClientKey,
        seat: TabletSeatId,
        device: InputDeviceId,
    },
}

/// Complete per-seat snapshot entry for a physical tablet pad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabletPadSnapshot {
    pub device: InputDeviceId,
    pub descriptor: Option<super::pad_descriptor::TabletPadWireDescriptor>,
}

/// One translated pad operation routed only to seats that own its pad.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TabletPadDelivery<ClientKey> {
    pub client: ClientKey,
    pub seat: TabletSeatId,
    pub event: super::pad_event_translation::TabletPadWireEvent,
}

/// Coordinates tool eligibility, protocol descriptors and client publication.
#[derive(Debug)]
pub(crate) struct TabletWaylandManager<ClientKey> {
    tools: HashMap<NativeTabletToolId, TabletToolWireDescriptor>,
    pads: HashSet<InputDeviceId>,
    pad_topology: HashMap<InputDeviceId, aurea_input_linux::TabletPadDescriptor>,
    pad_descriptors: HashMap<InputDeviceId, super::pad_descriptor::TabletPadWireDescriptor>,
    resources: TabletResourceRegistry<ClientKey>,
}

impl<ClientKey> Default for TabletWaylandManager<ClientKey> {
    fn default() -> Self {
        Self {
            tools: HashMap::new(),
            pads: HashSet::new(),
            pad_topology: HashMap::new(),
            pad_descriptors: HashMap::new(),
            resources: TabletResourceRegistry::default(),
        }
    }
}

impl<ClientKey: Eq + Hash + Clone> TabletWaylandManager<ClientKey> {
    /// Publishes all currently known tools to a newly created client seat.
    /// The returned descriptors are the exact snapshot the Wayland adapter
    /// must announce to that seat, in deterministic tool identity order.
    pub(crate) fn publish_snapshot_to_seat(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
    ) -> Vec<(NativeTabletToolId, TabletToolWireDescriptor)> {
        let mut tools: Vec<_> = self
            .tools
            .iter()
            .map(|(id, descriptor)| (*id, descriptor.clone()))
            .collect();
        tools.sort_by_key(|(id, _)| (id.device.0, id.serial, id.tool_id));
        let newly_published =
            self.resources
                .publish_tools(client, seat, tools.iter().map(|(id, _)| *id));
        let published: std::collections::HashSet<_> = newly_published.into_iter().collect();
        tools
            .into_iter()
            .filter(|(id, _)| published.contains(id))
            .collect()
    }

    /// Registers or refreshes a tool and prepares announcements for every
    /// already-bound tablet seat. The caller sends each Added action on the
    /// owning Wayland client connection.
    pub(crate) fn register_tool_for_existing_clients(
        &mut self,
        tool: NativeTabletToolId,
        metadata: TabletToolMetadata,
    ) -> Vec<TabletToolPublication<ClientKey>> {
        let Some(descriptor) = tool_wire_descriptor(metadata) else {
            return self.remove_tool_for_existing_clients(tool);
        };

        // A protocol object's type and advertised capabilities are immutable.
        // If hardware metadata changes, retire the old publication before
        // announcing a fresh object with the new descriptor.
        let mut notifications = Vec::new();
        if self
            .tools
            .get(&tool)
            .is_some_and(|current| current != &descriptor)
        {
            notifications.extend(self.remove_tool_for_existing_clients(tool));
        }

        self.tools.insert(tool, descriptor.clone());
        notifications.extend(
            self.resources
                .publish_tool_to_all_seats(tool)
                .into_iter()
                .map(|(client, seat)| TabletToolPublication::Added {
                    client,
                    seat,
                    tool,
                    descriptor: descriptor.clone(),
                }),
        );
        notifications
    }

    /// Removes a physical tool and prepares removal notifications for every
    /// seat that had previously received it.
    pub(crate) fn remove_tool_for_existing_clients(
        &mut self,
        tool: NativeTabletToolId,
    ) -> Vec<TabletToolPublication<ClientKey>>
    where
        ClientKey: Clone,
    {
        self.tools.remove(&tool);
        self.resources
            .unpublish_tool(tool)
            .into_iter()
            .map(|(client, seat)| TabletToolPublication::Removed { client, seat, tool })
            .collect()
    }

    /// Creates a tablet-seat resource identity owned by one client.
    pub(crate) fn create_client_seat(&mut self, client: ClientKey) -> Option<TabletSeatId> {
        self.resources.create_seat(client)
    }

    /// Destroys a seat only when the requesting client owns it.
    pub(crate) fn destroy_client_seat(&mut self, client: &ClientKey, seat: TabletSeatId) -> bool {
        self.resources.destroy_seat(client, seat).is_some()
    }

    /// Clears tool publication and tablet-seat state on client disconnect.
    pub(crate) fn remove_client(&mut self, client: &ClientKey) -> usize {
        self.resources.remove_client(client)
    }

    /// Announces a newly discovered physical pad to every existing seat.
    pub(crate) fn publish_pad_snapshot_to_seat(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
    ) -> Vec<TabletPadSnapshot> {
        let mut pads: Vec<_> = self.pads.iter().copied().collect();
        pads.sort_by_key(|device| device.0);
        pads.into_iter()
            // tablet-v2 requires a valid group topology for every pad object.
            .filter(|device| self.pad_descriptors.contains_key(device))
            .filter(|device| self.resources.publish_pad(client, seat, *device))
            .filter_map(|device| {
                self.pad_descriptors
                    .get(&device)
                    .cloned()
                    .map(|descriptor| TabletPadSnapshot {
                        device,
                        descriptor: Some(descriptor),
                    })
            })
            .collect()
    }

    pub(crate) fn register_pad_for_existing_clients(
        &mut self,
        device: InputDeviceId,
        topology: Option<aurea_input_linux::TabletPadDescriptor>,
    ) -> Vec<TabletPadPublication<ClientKey>> {
        self.pads.insert(device);
        let descriptor = topology
            .as_ref()
            .and_then(super::pad_descriptor::pad_wire_descriptor);
        if let Some(topology) = topology {
            self.pad_topology.insert(device, topology);
        }

        let Some(descriptor) = descriptor else {
            // Do not publish a tablet-v2 pad without a complete, validated
            // group description. Retire a prior publication if topology
            // becomes unavailable during a device refresh.
            self.pad_descriptors.remove(&device);
            return self
                .resources
                .unpublish_pad(device)
                .into_iter()
                .map(|(client, seat)| TabletPadPublication::Removed {
                    client,
                    seat,
                    device,
                })
                .collect();
        };

        let previous = self.pad_descriptors.insert(device, descriptor.clone());
        let mut notifications = Vec::new();
        if previous
            .as_ref()
            .is_some_and(|current| current != &descriptor)
        {
            notifications.extend(self.resources.unpublish_pad(device).into_iter().map(
                |(client, seat)| TabletPadPublication::Removed {
                    client,
                    seat,
                    device,
                },
            ));
        }
        notifications.extend(
            self.resources
                .publish_pad_to_all_seats(device)
                .into_iter()
                .map(|(client, seat)| TabletPadPublication::Added {
                    client,
                    seat,
                    device,
                    descriptor: Some(descriptor.clone()),
                }),
        );
        notifications
    }

    /// Retires a physical pad from every seat that had received it.
    pub(crate) fn remove_pad_for_existing_clients(
        &mut self,
        device: InputDeviceId,
    ) -> Vec<TabletPadPublication<ClientKey>> {
        self.pads.remove(&device);
        self.pad_topology.remove(&device);
        self.pad_descriptors.remove(&device);
        self.resources
            .unpublish_pad(device)
            .into_iter()
            .map(|(client, seat)| TabletPadPublication::Removed {
                client,
                seat,
                device,
            })
            .collect()
    }

    /// Routes a translated pad event to every client seat that published
    /// the originating physical pad. Unpublished devices are never broadcast.
    pub(crate) fn route_pad_event(
        &self,
        event: super::pad_event_translation::TabletPadWireEvent,
    ) -> Vec<TabletPadDelivery<ClientKey>> {
        let device = match &event {
            super::pad_event_translation::TabletPadWireEvent::Button { device, .. }
            | super::pad_event_translation::TabletPadWireEvent::Key { device, .. }
            | super::pad_event_translation::TabletPadWireEvent::Ring { device, .. }
            | super::pad_event_translation::TabletPadWireEvent::Strip { device, .. } => *device,
        };
        self.resources
            .seats_publishing_pad(device)
            .into_iter()
            .map(|(client, seat)| TabletPadDelivery {
                client,
                seat,
                event: event.clone(),
            })
            .collect()
    }

    pub(crate) fn pad_descriptor(
        &self,
        device: InputDeviceId,
    ) -> Option<&super::pad_descriptor::TabletPadWireDescriptor> {
        self.pad_descriptors.get(&device)
    }

    pub(crate) fn pad_topology(
        &self,
        device: InputDeviceId,
    ) -> Option<&aurea_input_linux::TabletPadDescriptor> {
        self.pad_topology.get(&device)
    }

    pub(crate) fn is_pad_published(
        &self,
        client: &ClientKey,
        seat: TabletSeatId,
        device: InputDeviceId,
    ) -> bool {
        self.resources.is_pad_published(client, seat, device)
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
        seat: TabletSeatId,
        tool: &NativeTabletToolId,
    ) -> bool {
        self.resources.is_published(client, seat, tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{InputDeviceId, InputTabletToolType};

    fn tool(device: u64) -> NativeTabletToolId {
        NativeTabletToolId {
            device: InputDeviceId(device),
            serial: 10,
            tool_id: 1,
        }
    }

    fn pad_topology() -> aurea_input_linux::TabletPadDescriptor {
        aurea_input_linux::TabletPadDescriptor {
            button_count: 2,
            ring_count: 1,
            strip_count: 0,
            groups: vec![aurea_input_linux::TabletPadModeGroupDescriptor {
                index: 0,
                current_mode: 0,
                mode_count: 1,
                buttons: vec![0, 1],
                rings: vec![0],
                strips: vec![],
                mode_switch_buttons: vec![],
            }],
        }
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
    fn registering_pad_publishes_once_to_each_existing_seat() {
        let device = InputDeviceId(91);
        let mut manager = TabletWaylandManager::<u64>::default();
        let first = manager.create_client_seat(7).unwrap();
        let second = manager.create_client_seat(8).unwrap();

        let added = manager.register_pad_for_existing_clients(device, Some(pad_topology()));
        assert_eq!(added.len(), 2);
        assert!(added.iter().all(|item| matches!(
            item,
            TabletPadPublication::Added { device: published, .. } if *published == device
        )));
        assert!(manager.is_pad_published(&7, first, device));
        assert!(manager.is_pad_published(&8, second, device));
        assert!(
            manager
                .register_pad_for_existing_clients(device, Some(pad_topology()))
                .is_empty()
        );

        let removed = manager.remove_pad_for_existing_clients(device);
        assert_eq!(removed.len(), 2);
        assert!(removed.iter().all(|item| matches!(
            item,
            TabletPadPublication::Removed { device: published, .. } if *published == device
        )));
        assert!(!manager.is_pad_published(&7, first, device));
        assert!(!manager.is_pad_published(&8, second, device));
    }

    #[test]
    fn late_client_receives_snapshot_of_already_connected_pads() {
        let first_pad = InputDeviceId(4);
        let second_pad = InputDeviceId(2);
        let mut manager = TabletWaylandManager::<u64>::default();
        manager.register_pad_for_existing_clients(first_pad, Some(pad_topology()));
        manager.register_pad_for_existing_clients(second_pad, Some(pad_topology()));

        let seat = manager.create_client_seat(42).unwrap();
        let snapshot = manager.publish_pad_snapshot_to_seat(&42, seat);
        assert_eq!(
            snapshot
                .iter()
                .map(|entry| entry.device)
                .collect::<Vec<_>>(),
            vec![second_pad, first_pad],
        );
        assert!(snapshot.iter().all(|entry| entry.descriptor.is_some()));
        assert!(manager.publish_pad_snapshot_to_seat(&42, seat).is_empty());
        assert!(manager.is_pad_published(&42, seat, first_pad));
        assert!(manager.is_pad_published(&42, seat, second_pad));
    }

    #[test]
    fn pad_without_valid_topology_is_not_published_and_can_be_retried() {
        let device = InputDeviceId(11);
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(42).unwrap();

        assert!(
            manager
                .register_pad_for_existing_clients(device, None)
                .is_empty()
        );
        assert!(!manager.is_pad_published(&42, seat, device));
        assert!(manager.publish_pad_snapshot_to_seat(&42, seat).is_empty());

        let added = manager.register_pad_for_existing_clients(device, Some(pad_topology()));
        assert_eq!(added.len(), 1);
        assert!(matches!(
            &added[0],
            TabletPadPublication::Added { client: 42, seat: published_seat, descriptor: Some(_), .. }
                if *published_seat == seat
        ));
        assert!(manager.is_pad_published(&42, seat, device));
    }

    #[test]
    fn late_client_receives_full_pad_descriptor_snapshot() {
        let device = InputDeviceId(12);
        let topology = aurea_input_linux::TabletPadDescriptor {
            button_count: 2,
            ring_count: 1,
            strip_count: 0,
            groups: vec![aurea_input_linux::TabletPadModeGroupDescriptor {
                index: 0,
                current_mode: 0,
                mode_count: 1,
                buttons: vec![0, 1],
                rings: vec![0],
                strips: vec![],
                mode_switch_buttons: vec![],
            }],
        };
        let mut manager = TabletWaylandManager::<u64>::default();
        manager.register_pad_for_existing_clients(device, Some(topology));
        let seat = manager.create_client_seat(42).unwrap();

        let snapshot = manager.publish_pad_snapshot_to_seat(&42, seat);
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].device, device);
        assert_eq!(snapshot[0].descriptor.as_ref().unwrap().groups.len(), 1);
        assert_eq!(snapshot[0].descriptor.as_ref().unwrap().button_count, 2);
    }

    #[test]
    fn pad_events_are_routed_only_to_seats_that_published_the_pad() {
        let device = InputDeviceId(93);
        let mut manager = TabletWaylandManager::<u64>::default();
        let owning_seat = manager.create_client_seat(7).unwrap();
        manager.register_pad_for_existing_clients(device, Some(pad_topology()));
        let _unrelated_seat = manager.create_client_seat(8).unwrap();

        let event = super::super::pad_event_translation::TabletPadWireEvent::Key {
            device,
            key: 0x1008,
            state: 1,
            timestamp: 5,
        };
        let deliveries = manager.route_pad_event(event.clone());
        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].client, 7);
        assert_eq!(deliveries[0].seat, owning_seat);
        assert_eq!(deliveries[0].event, event);
    }

    #[test]
    fn pad_topology_is_retained_until_device_removal() {
        let device = InputDeviceId(94);
        let topology = aurea_input_linux::TabletPadDescriptor {
            button_count: 4,
            ring_count: 1,
            strip_count: 0,
            groups: vec![aurea_input_linux::TabletPadModeGroupDescriptor {
                index: 0,
                current_mode: 0,
                mode_count: 2,
                buttons: vec![0, 1, 2, 3],
                rings: vec![0],
                strips: vec![],
                mode_switch_buttons: vec![3],
            }],
        };
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(7).unwrap();
        let publications =
            manager.register_pad_for_existing_clients(device, Some(topology.clone()));

        assert_eq!(publications.len(), 1);
        assert!(matches!(
            &publications[0],
            TabletPadPublication::Added { client: 7, seat: published_seat, descriptor: Some(_), .. }
                if *published_seat == seat
        ));
        assert_eq!(manager.pad_topology(device), Some(&topology));
        assert_eq!(manager.pad_descriptor(device).unwrap().groups.len(), 1);
        manager.remove_pad_for_existing_clients(device);
        assert!(manager.pad_topology(device).is_none());
        assert!(manager.pad_descriptor(device).is_none());
    }

    #[test]
    fn registering_tool_publishes_to_existing_seats_exactly_once() {
        let id = tool(1);
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(7).unwrap();
        assert!(
            manager
                .register_tool_for_existing_clients(id, metadata(InputTabletToolType::Pen))
                .iter()
                .any(|item| matches!(item, TabletToolPublication::Added { .. }))
        );
        assert!(manager.is_published(&7, seat, &id));
        assert!(
            manager
                .register_tool_for_existing_clients(id, metadata(InputTabletToolType::Pen))
                .is_empty()
        );
        assert_eq!(manager.descriptor(&id).unwrap().capabilities, vec![2]);
    }

    #[test]
    fn unsupported_tool_is_never_published_to_existing_seats() {
        let id = tool(8);
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(7).unwrap();

        let notifications =
            manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Unknown));

        assert!(notifications.is_empty());
        assert!(manager.descriptor(&id).is_none());
        assert!(!manager.is_published(&7, seat, &id));
    }

    #[test]
    fn manager_snapshots_existing_tools_for_late_clients() {
        let first = tool(1);
        let second = tool(2);
        let mut manager = TabletWaylandManager::<u64>::default();
        manager.register_tool_for_existing_clients(first, metadata(InputTabletToolType::Pen));
        manager.register_tool_for_existing_clients(second, metadata(InputTabletToolType::Eraser));
        let seat = manager.create_client_seat(7).unwrap();

        let snapshot = manager.publish_snapshot_to_seat(&7, seat);
        assert_eq!(snapshot.len(), 2);
        assert!(snapshot.iter().any(|(id, _)| *id == first));
        assert!(snapshot.iter().any(|(id, _)| *id == second));
        assert!(manager.publish_snapshot_to_seat(&7, seat).is_empty());
    }

    #[test]
    fn metadata_replacement_retires_old_publications_before_republishing() {
        let id = tool(4);
        let mut manager = TabletWaylandManager::<u64>::default();
        let first_seat = manager.create_client_seat(7).unwrap();
        let second_seat = manager.create_client_seat(8).unwrap();

        let initial =
            manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Pen));
        assert_eq!(initial.len(), 2);
        assert!(
            initial
                .iter()
                .all(|item| matches!(item, TabletToolPublication::Added { .. }))
        );

        let replacement = manager.register_tool_for_existing_clients(
            id,
            TabletToolMetadata {
                tool_type: InputTabletToolType::Eraser,
                hardware_serial: 100,
                hardware_id_wacom: 200,
                has_pressure: true,
                has_tilt: true,
            },
        );
        assert_eq!(replacement.len(), 4);
        assert!(matches!(
            replacement[0],
            TabletToolPublication::Removed { .. }
        ));
        assert!(matches!(
            replacement[1],
            TabletToolPublication::Removed { .. }
        ));
        assert!(
            replacement[2..]
                .iter()
                .all(|item| matches!(item, TabletToolPublication::Added { .. }))
        );

        // Every removal is sent before any replacement announcement, and
        // both phases follow the globally allocated seat identity.
        let removed_seats: Vec<_> = replacement[..2]
            .iter()
            .map(|item| match item {
                TabletToolPublication::Removed { seat, .. } => *seat,
                TabletToolPublication::Added { .. } => unreachable!("removals precede additions"),
            })
            .collect();
        let added_seats: Vec<_> = replacement[2..]
            .iter()
            .map(|item| match item {
                TabletToolPublication::Added { seat, .. } => *seat,
                TabletToolPublication::Removed { .. } => unreachable!("additions follow removals"),
            })
            .collect();
        assert_eq!(removed_seats, vec![first_seat, second_seat]);
        assert_eq!(added_seats, vec![first_seat, second_seat]);

        assert!(manager.is_published(&7, first_seat, &id));
        assert!(manager.is_published(&8, second_seat, &id));
        assert_eq!(manager.descriptor(&id).unwrap().tool_type, 0x141);
        assert_eq!(manager.descriptor(&id).unwrap().capabilities, vec![1, 2]);
    }

    #[test]
    fn unsupported_replacement_emits_removals_for_all_seats() {
        let id = tool(5);
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(7).unwrap();
        manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Pen));

        let removed =
            manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Unknown));
        assert_eq!(removed.len(), 1);
        assert!(matches!(removed[0], TabletToolPublication::Removed { .. }));
        assert!(manager.descriptor(&id).is_none());
        assert!(!manager.is_published(&7, seat, &id));
    }

    #[test]
    fn manager_rejects_unknown_tool_and_cleans_old_publications() {
        let id = tool(2);
        let mut manager = TabletWaylandManager::<u64>::default();
        let seat = manager.create_client_seat(7).unwrap();
        manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Pen));
        let removed =
            manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Unknown));
        assert_eq!(removed.len(), 1);
        assert!(matches!(removed[0], TabletToolPublication::Removed { .. }));
        assert!(manager.descriptor(&id).is_none());
        assert!(!manager.is_published(&7, seat, &id));
    }

    #[test]
    fn manager_removes_client_state_without_affecting_other_clients() {
        let id = tool(3);
        let mut manager = TabletWaylandManager::<u64>::default();
        let first_seat = manager.create_client_seat(7).unwrap();
        let second_seat = manager.create_client_seat(8).unwrap();
        manager.register_tool_for_existing_clients(id, metadata(InputTabletToolType::Eraser));
        assert_eq!(manager.remove_client(&7), 1);
        assert!(!manager.is_published(&7, first_seat, &id));
        assert!(manager.is_published(&8, second_seat, &id));
    }
}
