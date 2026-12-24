// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks tablet-seat resources and published tools per Wayland client.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use aurea_desktop_api::input::InputDeviceId;

use crate::server::tablet::NativeTabletToolId;

/// Stable compositor-side identity for one client-owned tablet-seat resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TabletSeatId(u64);

#[derive(Debug, Default)]
struct ClientTabletResources {
    seats: HashMap<TabletSeatId, SeatPublications>,
}

#[derive(Debug, Default)]
struct SeatPublications {
    tools: HashSet<NativeTabletToolId>,
    pads: HashSet<InputDeviceId>,
}

/// Owns the client-to-seat and seat-to-tool relationships.
#[derive(Debug)]
pub(crate) struct TabletResourceRegistry<ClientKey> {
    next_seat_id: u64,
    clients: HashMap<ClientKey, ClientTabletResources>,
}

impl<ClientKey> Default for TabletResourceRegistry<ClientKey> {
    fn default() -> Self {
        Self {
            next_seat_id: 1,
            clients: HashMap::new(),
        }
    }
}

impl<ClientKey: Eq + Hash> TabletResourceRegistry<ClientKey> {
    /// Allocates a unique seat identity for the requesting client.
    /// Exhaustion is reported instead of reusing an identity.
    pub(crate) fn create_seat(&mut self, client: ClientKey) -> Option<TabletSeatId> {
        let next = self.next_seat_id.checked_add(1)?;
        let id = TabletSeatId(self.next_seat_id);
        self.next_seat_id = next;
        self.clients
            .entry(client)
            .or_default()
            .seats
            .insert(id, SeatPublications::default());
        Some(id)
    }

    /// Publishes a tool only through a seat owned by the target client.
    pub(crate) fn publish_tool(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
        tool: NativeTabletToolId,
    ) -> bool {
        self.clients
            .get_mut(client)
            .and_then(|resources| resources.seats.get_mut(&seat))
            .is_some_and(|published| published.tools.insert(tool))
    }

    /// Publishes a newly discovered tool to every existing seat.
    /// Returns the exact client/seat pairs that gained the publication.
    pub(crate) fn publish_tool_to_all_seats(
        &mut self,
        tool: NativeTabletToolId,
    ) -> Vec<(ClientKey, TabletSeatId)>
    where
        ClientKey: Clone,
    {
        let mut published = Vec::new();
        for (client, resources) in &mut self.clients {
            for (seat, seat_publications) in &mut resources.seats {
                if seat_publications.tools.insert(tool) {
                    published.push((client.clone(), *seat));
                }
            }
        }
        // Seat IDs are globally unique, so this gives callers a stable
        // notification order without requiring ClientKey to implement Ord.
        published.sort_by_key(|(_, seat)| *seat);
        published
    }

    /// Removes one seat and all tool/pad publications owned by it.
    pub(crate) fn destroy_seat(&mut self, client: &ClientKey, seat: TabletSeatId) -> Option<usize> {
        let resources = self.clients.get_mut(client)?;
        let removed = resources
            .seats
            .remove(&seat)
            .map(|published| published.tools.len() + published.pads.len())?;
        if resources.seats.is_empty() {
            self.clients.remove(client);
        }
        Some(removed)
    }

    /// Removes a physical tool from every seat and client, returning affected seats.
    pub(crate) fn unpublish_tool(
        &mut self,
        tool: NativeTabletToolId,
    ) -> Vec<(ClientKey, TabletSeatId)>
    where
        ClientKey: Clone,
    {
        let mut removed = Vec::new();
        for (client, resources) in &mut self.clients {
            for (seat, published) in &mut resources.seats {
                if published.tools.remove(&tool) {
                    removed.push((client.clone(), *seat));
                }
            }
        }
        // Keep protocol teardown ordering reproducible across runs.
        removed.sort_by_key(|(_, seat)| *seat);
        removed
    }

    /// Removes all tablet-seat resources and their tool/pad publications on disconnect.
    pub(crate) fn remove_client(&mut self, client: &ClientKey) -> usize {
        self.clients.remove(client).map_or(0, |resources| {
            resources
                .seats
                .values()
                .map(|published| published.tools.len() + published.pads.len())
                .sum()
        })
    }

    pub(crate) fn owns(&self, client: &ClientKey, seat: TabletSeatId) -> bool {
        self.clients
            .get(client)
            .is_some_and(|resources| resources.seats.contains_key(&seat))
    }

    /// Publishes a snapshot of all currently registered tools to one owned seat.
    /// Returns only tools newly added to that seat.
    pub(crate) fn publish_tools(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
        tools: impl IntoIterator<Item = NativeTabletToolId>,
    ) -> Vec<NativeTabletToolId> {
        let Some(target) = self
            .clients
            .get_mut(client)
            .and_then(|resources| resources.seats.get_mut(&seat))
        else {
            return Vec::new();
        };

        tools
            .into_iter()
            .filter(|tool| target.tools.insert(*tool))
            .collect()
    }

    pub(crate) fn is_published(
        &self,
        client: &ClientKey,
        seat: TabletSeatId,
        tool: &NativeTabletToolId,
    ) -> bool {
        self.clients
            .get(client)
            .and_then(|resources| resources.seats.get(&seat))
            .is_some_and(|published| published.tools.contains(tool))
    }

    /// Publishes a physical pad through one client-owned tablet seat.
    pub(crate) fn publish_pad(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
        device: InputDeviceId,
    ) -> bool {
        self.clients
            .get_mut(client)
            .and_then(|resources| resources.seats.get_mut(&seat))
            .is_some_and(|published| published.pads.insert(device))
    }

    /// Publishes a newly discovered pad to every existing client seat.
    pub(crate) fn publish_pad_to_all_seats(
        &mut self,
        device: InputDeviceId,
    ) -> Vec<(ClientKey, TabletSeatId)>
    where
        ClientKey: Clone,
    {
        let mut published = Vec::new();
        for (client, resources) in &mut self.clients {
            for (seat, publications) in &mut resources.seats {
                if publications.pads.insert(device) {
                    published.push((client.clone(), *seat));
                }
            }
        }
        published.sort_by_key(|(_, seat)| *seat);
        published
    }

    /// Removes one physical pad from all client seats.
    pub(crate) fn unpublish_pad(&mut self, device: InputDeviceId) -> Vec<(ClientKey, TabletSeatId)>
    where
        ClientKey: Clone,
    {
        let mut removed = Vec::new();
        for (client, resources) in &mut self.clients {
            for (seat, publications) in &mut resources.seats {
                if publications.pads.remove(&device) {
                    removed.push((client.clone(), *seat));
                }
            }
        }
        removed.sort_by_key(|(_, seat)| *seat);
        removed
    }

    /// Returns only client seats that own the requested physical pad.
    pub(crate) fn seats_publishing_pad(
        &self,
        device: InputDeviceId,
    ) -> Vec<(ClientKey, TabletSeatId)>
    where
        ClientKey: Clone,
    {
        let mut owners = Vec::new();
        for (client, resources) in &self.clients {
            for (seat, published) in &resources.seats {
                if published.pads.contains(&device) {
                    owners.push((client.clone(), *seat));
                }
            }
        }
        owners.sort_by_key(|(_, seat)| *seat);
        owners
    }

    pub(crate) fn is_pad_published(
        &self,
        client: &ClientKey,
        seat: TabletSeatId,
        device: InputDeviceId,
    ) -> bool {
        self.clients
            .get(client)
            .and_then(|resources| resources.seats.get(&seat))
            .is_some_and(|published| published.pads.contains(&device))
    }

    pub(crate) fn seat_count(&self, client: &ClientKey) -> usize {
        self.clients
            .get(client)
            .map_or(0, |resources| resources.seats.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::InputDeviceId;

    fn tool(device: u64) -> NativeTabletToolId {
        NativeTabletToolId {
            device: InputDeviceId(device),
            serial: 10,
            tool_id: 1,
        }
    }

    #[test]
    fn seats_and_publications_are_scoped_to_their_client() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(10).unwrap();
        let second = registry.create_seat(10).unwrap();
        let other_client = registry.create_seat(20).unwrap();
        let pen = tool(1);

        assert_ne!(first, second);
        assert_ne!(first, other_client);
        assert!(registry.publish_tool(&10, first, pen));
        assert!(!registry.publish_tool(&20, first, pen));
        assert!(registry.is_published(&10, first, &pen));
        assert!(!registry.is_published(&10, second, &pen));
        assert!(registry.owns(&20, other_client));
    }

    #[test]
    fn snapshot_publishes_only_new_tools_to_the_owned_seat() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let seat = registry.create_seat(10).unwrap();
        let first = tool(1);
        let second = tool(2);

        assert_eq!(
            registry.publish_tools(&10, seat, [first, second, first]),
            vec![first, second]
        );
        assert!(
            registry
                .publish_tools(&10, seat, [first, second])
                .is_empty()
        );
        assert!(registry.publish_tools(&20, seat, [tool(3)]).is_empty());
    }

    #[test]
    fn destroying_seat_cleans_its_tools_and_checks_owner() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let seat = registry.create_seat(10).unwrap();
        let pen = tool(1);
        registry.publish_tool(&10, seat, pen);

        assert_eq!(registry.destroy_seat(&20, seat), None);
        assert_eq!(registry.destroy_seat(&10, seat), Some(1));
        assert!(!registry.owns(&10, seat));
    }

    #[test]
    fn destroying_seat_counts_and_releases_tools_and_pads() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let seat = registry.create_seat(10).unwrap();
        registry.publish_tool(&10, seat, tool(1));
        registry.publish_pad(&10, seat, InputDeviceId(77));

        assert_eq!(registry.destroy_seat(&10, seat), Some(2));
        assert!(!registry.owns(&10, seat));
    }

    #[test]
    fn disconnect_counts_both_tool_and_pad_publications() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let seat = registry.create_seat(10).unwrap();
        registry.publish_tool(&10, seat, tool(1));
        registry.publish_pad(&10, seat, InputDeviceId(78));

        assert_eq!(registry.remove_client(&10), 2);
        assert_eq!(registry.seat_count(&10), 0);
    }

    #[test]
    fn tool_removal_cleans_every_seat() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(10).unwrap();
        let second = registry.create_seat(20).unwrap();
        let pen = tool(1);
        registry.publish_tool(&10, first, pen);
        registry.publish_tool(&20, second, pen);

        assert_eq!(registry.unpublish_tool(pen).len(), 2);
        assert!(!registry.is_published(&10, first, &pen));
        assert!(!registry.is_published(&20, second, &pen));
    }

    #[test]
    fn bulk_publication_and_removal_are_ordered_by_seat_identity() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(30).unwrap();
        let second = registry.create_seat(10).unwrap();
        let third = registry.create_seat(20).unwrap();
        let pen = tool(9);

        let added = registry.publish_tool_to_all_seats(pen);
        let added_seats: Vec<_> = added.iter().map(|(_, seat)| *seat).collect();
        assert_eq!(added_seats, vec![first, second, third]);

        let removed = registry.unpublish_tool(pen);
        let removed_seats: Vec<_> = removed.iter().map(|(_, seat)| *seat).collect();
        assert_eq!(removed_seats, vec![first, second, third]);
    }

    #[test]
    fn pad_publications_are_client_and_seat_scoped() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(10).unwrap();
        let second = registry.create_seat(20).unwrap();
        let pad = InputDeviceId(77);

        assert!(registry.publish_pad(&10, first, pad));
        assert!(!registry.publish_pad(&10, first, pad));
        assert!(!registry.is_pad_published(&20, second, pad));
        assert!(registry.is_pad_published(&10, first, pad));
        assert_eq!(registry.unpublish_pad(pad), vec![(10, first)]);
        assert!(!registry.is_pad_published(&10, first, pad));
    }

    #[test]
    fn newly_discovered_pad_is_published_in_stable_seat_order() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(30).unwrap();
        let second = registry.create_seat(10).unwrap();
        let third = registry.create_seat(20).unwrap();
        let pad = InputDeviceId(88);

        let added = registry.publish_pad_to_all_seats(pad);
        assert_eq!(
            added.iter().map(|(_, seat)| *seat).collect::<Vec<_>>(),
            vec![first, second, third],
        );
        assert!(registry.publish_pad_to_all_seats(pad).is_empty());
    }

    #[test]
    fn disconnect_releases_only_that_clients_resources() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(10).unwrap();
        let surviving = registry.create_seat(20).unwrap();
        registry.publish_tool(&10, first, tool(1));
        registry.publish_tool(&20, surviving, tool(2));

        assert_eq!(registry.remove_client(&10), 1);
        assert_eq!(registry.seat_count(&10), 0);
        assert!(registry.owns(&20, surviving));
    }
}
