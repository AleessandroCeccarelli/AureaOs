// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resource-scoped aggregation for wl_buffer.release.

use std::collections::HashMap;

use wayland_server::{
    Resource,
    backend::ObjectId,
    protocol::wl_buffer::{self, WlBuffer},
};

use super::{BufferReleaseCycleId, PreparedResourceUse};
use crate::core::buffer_use::BufferUseId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResourceReleaseError {
    SequenceExhausted,
    ResourceNotAlive,
    ResourceMismatch,
    DuplicateUse,
    UnknownReservation,
    NotPublished,
    AlreadyClosed,
    EventDeliveryFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UseState {
    Prepared,
    Open,
    Closed,
}

#[derive(Debug, Default)]
struct ReleaseCycle {
    uses: HashMap<BufferUseId, UseState>,
}

#[derive(Debug)]
struct ResourceEntry {
    resource: WlBuffer,
    next_cycle: Option<u64>,
    active_cycle: Option<BufferReleaseCycleId>,
    cycles: HashMap<BufferReleaseCycleId, ReleaseCycle>,
}

/// Owner-thread coordinator. It never infers quiescence from object destruction.
#[derive(Debug, Default)]
pub(crate) struct ResourceReleaseRegistry {
    resources: HashMap<ObjectId, ResourceEntry>,
    use_cycles: HashMap<BufferUseId, BufferReleaseCycleId>,
}

impl ResourceReleaseRegistry {
    /// Reserves participation before the associated surface snapshot is published.
    pub(crate) fn prepare_use(
        &mut self,
        resource: WlBuffer,
        buffer_use: BufferUseId,
    ) -> Result<PreparedResourceUse, ResourceReleaseError> {
        if !resource.is_alive() {
            return Err(ResourceReleaseError::ResourceNotAlive);
        }
        if self.use_cycles.contains_key(&buffer_use) {
            return Err(ResourceReleaseError::DuplicateUse);
        }
        let resource_id = resource.id();
        if buffer_use.buffer_object_id() != &resource_id {
            return Err(ResourceReleaseError::ResourceMismatch);
        }
        let entry = self
            .resources
            .entry(resource_id.clone())
            .or_insert_with(|| ResourceEntry {
                resource: resource.clone(),
                next_cycle: Some(1),
                active_cycle: None,
                cycles: HashMap::new(),
            });

        let cycle = match entry.active_cycle.clone() {
            Some(cycle) => cycle,
            None => {
                let sequence = entry
                    .next_cycle
                    .ok_or(ResourceReleaseError::SequenceExhausted)?;
                let cycle = BufferReleaseCycleId::new(&resource, sequence)
                    .ok_or(ResourceReleaseError::SequenceExhausted)?;
                entry.next_cycle = sequence.checked_add(1);
                entry.active_cycle = Some(cycle.clone());
                entry.cycles.insert(cycle.clone(), ReleaseCycle::default());
                cycle
            }
        };

        let release_cycle = entry
            .cycles
            .get_mut(&cycle)
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        if release_cycle
            .uses
            .insert(buffer_use.clone(), UseState::Prepared)
            .is_some()
        {
            return Err(ResourceReleaseError::DuplicateUse);
        }
        let token = PreparedResourceUse::new(cycle.clone(), buffer_use.clone());
        self.use_cycles.insert(buffer_use, cycle);
        Ok(token)
    }

    /// Makes a prepared participation visible after snapshot publication.
    pub(crate) fn publish_use(
        &mut self,
        token: &PreparedResourceUse,
    ) -> Result<(), ResourceReleaseError> {
        let cycle = self.cycle_mut(token)?;
        match cycle.uses.get_mut(token.buffer_use()) {
            Some(state) if *state == UseState::Prepared => {
                *state = UseState::Open;
                Ok(())
            }
            Some(_) => Err(ResourceReleaseError::NotPublished),
            None => Err(ResourceReleaseError::UnknownReservation),
        }
    }

    /// Rolls back a prepared participation if its snapshot was not published.
    pub(crate) fn cancel_prepared(
        &mut self,
        token: PreparedResourceUse,
    ) -> Result<(), ResourceReleaseError> {
        let entry = self
            .resources
            .get_mut(token.cycle().resource())
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        let cycle = entry
            .cycles
            .get_mut(token.cycle())
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        if cycle.uses.get(token.buffer_use()) != Some(&UseState::Prepared) {
            return Err(ResourceReleaseError::NotPublished);
        }
        cycle.uses.remove(token.buffer_use());
        self.use_cycles.remove(token.buffer_use());
        if cycle.uses.is_empty() {
            entry.cycles.remove(token.cycle());
            if entry.active_cycle.as_ref() == Some(token.cycle()) {
                entry.active_cycle = None;
            }
        }
        Ok(())
    }

    /// Closes one published use after its BufferUse has independently become quiescent.
    pub(crate) fn close_use(
        &mut self,
        buffer_use: &BufferUseId,
    ) -> Result<(), ResourceReleaseError> {
        let cycle_id = self
            .use_cycles
            .get(buffer_use)
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        let entry = self
            .resources
            .get_mut(cycle_id.resource())
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        let cycle = entry
            .cycles
            .get_mut(cycle_id)
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        match cycle.uses.get_mut(buffer_use) {
            Some(state) => match *state {
                UseState::Open => {
                    *state = UseState::Closed;
                    Ok(())
                }
                UseState::Prepared => Err(ResourceReleaseError::NotPublished),
                UseState::Closed => Err(ResourceReleaseError::AlreadyClosed),
            },
            None => Err(ResourceReleaseError::UnknownReservation),
        }
    }

    /// Emits each fully closed cycle once. A failed live-resource send remains retryable.
    pub(crate) fn send_ready_releases(&mut self) -> Result<usize, ResourceReleaseError> {
        let ready = self
            .resources
            .iter()
            .flat_map(|(resource_id, entry)| {
                entry
                    .cycles
                    .iter()
                    .filter(|(_, cycle)| {
                        !cycle.uses.is_empty()
                            && cycle.uses.values().all(|state| *state == UseState::Closed)
                    })
                    .map(move |(cycle_id, _)| (resource_id.clone(), cycle_id.clone()))
            })
            .collect::<Vec<_>>();

        let mut sent = 0;
        for (resource_id, cycle_id) in ready {
            let Some(entry) = self.resources.get(&resource_id) else {
                continue;
            };
            if entry.resource.is_alive() {
                entry
                    .resource
                    .send_event(wl_buffer::Event::Release)
                    .map_err(|_| ResourceReleaseError::EventDeliveryFailed)?;
                sent += 1;
            }

            let Some(entry) = self.resources.get_mut(&resource_id) else {
                continue;
            };
            if let Some(cycle) = entry.cycles.remove(&cycle_id) {
                for buffer_use in cycle.uses.keys() {
                    self.use_cycles.remove(buffer_use);
                }
            }
            if entry.active_cycle.as_ref() == Some(&cycle_id) {
                entry.active_cycle = None;
            }
            if entry.cycles.is_empty() && !entry.resource.is_alive() {
                self.resources.remove(&resource_id);
            }
        }
        Ok(sent)
    }

    fn cycle_mut(
        &mut self,
        token: &PreparedResourceUse,
    ) -> Result<&mut ReleaseCycle, ResourceReleaseError> {
        let entry = self
            .resources
            .get_mut(token.cycle().resource())
            .ok_or(ResourceReleaseError::UnknownReservation)?;
        entry
            .cycles
            .get_mut(token.cycle())
            .ok_or(ResourceReleaseError::UnknownReservation)
    }

    pub(crate) fn pending_cycle_count(&self) -> usize {
        self.resources
            .values()
            .map(|entry| entry.cycles.len())
            .sum()
    }
}
