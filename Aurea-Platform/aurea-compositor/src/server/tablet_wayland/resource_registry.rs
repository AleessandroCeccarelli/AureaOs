// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks tablet-seat resources created by individual Wayland clients.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Stable compositor-side identity for one client-owned tablet-seat resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TabletSeatId(u64);

/// Owns the client-to-tablet-seat relationship, independent of Wayland objects.
#[derive(Debug)]
pub(crate) struct TabletResourceRegistry<ClientKey> {
    next_seat_id: u64,
    seats: HashMap<ClientKey, HashSet<TabletSeatId>>,
}

impl<ClientKey> Default for TabletResourceRegistry<ClientKey> {
    fn default() -> Self {
        Self { next_seat_id: 1, seats: HashMap::new() }
    }
}

impl<ClientKey: Eq + Hash> TabletResourceRegistry<ClientKey> {
    /// Allocates a unique seat identity for the requesting client.
    /// Exhaustion is reported instead of reusing an identity.
    pub(crate) fn create_seat(&mut self, client: ClientKey) -> Option<TabletSeatId> {
        let id = TabletSeatId(self.next_seat_id);
        self.next_seat_id = self.next_seat_id.checked_add(1)?;
        self.seats.entry(client).or_default().insert(id);
        Some(id)
    }

    /// Removes one seat only from the client that owns it.
    pub(crate) fn destroy_seat(
        &mut self,
        client: &ClientKey,
        seat: TabletSeatId,
    ) -> bool {
        let Some(seats) = self.seats.get_mut(client) else { return false };
        let removed = seats.remove(&seat);
        if seats.is_empty() {
            self.seats.remove(client);
        }
        removed
    }

    /// Removes every tablet-seat resource owned by a disconnected client.
    pub(crate) fn remove_client(&mut self, client: &ClientKey) -> usize {
        self.seats.remove(client).map_or(0, |seats| seats.len())
    }

    pub(crate) fn owns(&self, client: &ClientKey, seat: TabletSeatId) -> bool {
        self.seats.get(client).is_some_and(|seats| seats.contains(&seat))
    }

    pub(crate) fn seat_count(&self, client: &ClientKey) -> usize {
        self.seats.get(client).map_or(0, HashSet::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_ids_are_unique_and_scoped_to_their_client() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let first = registry.create_seat(10).unwrap();
        let second = registry.create_seat(10).unwrap();
        let other_client = registry.create_seat(20).unwrap();

        assert_ne!(first, second);
        assert_ne!(first, other_client);
        assert!(registry.owns(&10, first));
        assert!(!registry.owns(&20, first));
        assert_eq!(registry.seat_count(&10), 2);
    }

    #[test]
    fn seat_cannot_be_destroyed_by_another_client() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        let seat = registry.create_seat(10).unwrap();

        assert!(!registry.destroy_seat(&20, seat));
        assert!(registry.owns(&10, seat));
        assert!(registry.destroy_seat(&10, seat));
        assert!(!registry.owns(&10, seat));
    }

    #[test]
    fn disconnect_releases_only_that_clients_seats() {
        let mut registry = TabletResourceRegistry::<u64>::default();
        registry.create_seat(10);
        registry.create_seat(10);
        let surviving = registry.create_seat(20).unwrap();

        assert_eq!(registry.remove_client(&10), 2);
        assert_eq!(registry.seat_count(&10), 0);
        assert!(registry.owns(&20, surviving));
    }
}
