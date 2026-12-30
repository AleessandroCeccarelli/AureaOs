// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread registry for applied buffer uses and their consumer leases.

use std::collections::{HashMap, VecDeque};

use wayland_server::protocol::wl_buffer::WlBuffer;

use crate::{
    WaylandClientId,
    core::surface::{SurfaceCommitSnapshot, WaylandSurfaceId},
};

use super::{
    BufferUseAccounting, BufferUseId, BufferUseRecord, BufferUseRecordError, ConsumerDomain,
    ConsumerLeaseId,
};

/// An attachment transition that has crossed the surface commit boundary.
#[derive(Clone, Debug)]
pub(crate) enum BufferUseTransition {
    /// No attachment request was applied; preserve the current use identity.
    Unchanged,
    /// A new attachment was applied, including reattaching the same resource.
    Attach(WlBuffer),
    /// An explicit null-buffer attachment was applied.
    Detach,
}

/// Failure to apply an attachment transition to the buffer-use registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferUseRegistryError {
    GenerationExhausted,
    ClientMismatch,
    StaleSnapshot,
    Record(BufferUseRecordError),
}

impl From<BufferUseRecordError> for BufferUseRegistryError {
    fn from(error: BufferUseRecordError) -> Self {
        Self::Record(error)
    }
}

/// A validated attachment transition reserved for publication with a snapshot.
///
/// Detach and unchanged transitions also capture the current registry identity,
/// so a stale prepared operation cannot retire a newer attachment.
pub(crate) enum PreparedBufferUseTransition {
    Unchanged {
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        expected_current: Option<BufferUseId>,
    },
    Detach {
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        expected_current: Option<BufferUseId>,
        attachment_generation: u64,
    },
    Attach(PreparedBufferUse),
}

impl PreparedBufferUseTransition {
    pub(crate) fn prepared_use(&self) -> Option<&PreparedBufferUse> {
        match self {
            Self::Attach(prepared) => Some(prepared),
            Self::Unchanged { .. } | Self::Detach { .. } => None,
        }
    }
}

/// A capacity-reserved buffer use that has not crossed the publication boundary.
pub(crate) struct PreparedBufferUse {
    surface: WaylandSurfaceId,
    client: WaylandClientId,
    id: BufferUseId,
    buffer: WlBuffer,
    record: BufferUseRecord,
}

impl PreparedBufferUse {
    pub(crate) fn id(&self) -> &BufferUseId {
        &self.id
    }

    pub(crate) fn buffer(&self) -> &WlBuffer {
        &self.buffer
    }
}

/// Tracks the current applied use per surface and retired uses awaiting leases.
///
/// All methods are intended to be called by the Wayland owner thread. Consumer
/// completions are matched against the complete BufferUseId and lease token;
/// this registry never infers completion from surface or client destruction.
#[derive(Default)]
pub(crate) struct BufferUseRegistry {
    current: HashMap<WaylandSurfaceId, (WaylandClientId, BufferUseId)>,
    owners: HashMap<WaylandSurfaceId, WaylandClientId>,
    last_generation: HashMap<WaylandSurfaceId, u64>,
    records: HashMap<BufferUseId, BufferUseRecord>,
    quiescent_uses: VecDeque<BufferUseId>,
}

impl std::fmt::Debug for BufferUseRegistry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BufferUseRegistry")
            .field("records", &self.records.len())
            .finish_non_exhaustive()
    }
}

impl BufferUseRegistry {
    /// Applies one already-validated attachment transition.
    ///
    /// For Attach, the new record is reserved and constructed before the old
    /// record is retired. Capacity failure therefore leaves the current use
    /// untouched. Unchanged never creates a new use; Detach retires the old
    /// use but does not cancel its outstanding consumer leases.
    pub(crate) fn apply(
        &mut self,
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        attachment_generation: u64,
        transition: BufferUseTransition,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<Option<BufferUseId>, BufferUseRegistryError> {
        match transition {
            BufferUseTransition::Unchanged => match self.current.get(&surface) {
                Some((owner, id)) if owner == &client => Ok(Some(id.clone())),
                Some(_) => Err(BufferUseRegistryError::ClientMismatch),
                None => Ok(None),
            },
            BufferUseTransition::Detach => {
                if let Some((owner, _)) = self.current.get(&surface) {
                    if owner != &client {
                        return Err(BufferUseRegistryError::ClientMismatch);
                    }
                }
                if let Some((_, previous)) = self.current.remove(&surface) {
                    if let Some(record) = self.records.get_mut(&previous) {
                        record.retire();
                    }
                }
                self.collect_quiescent();
                Ok(None)
            }
            BufferUseTransition::Attach(buffer) => {
                let prepared = self.prepare_attach(
                    surface,
                    client,
                    attachment_generation,
                    buffer,
                    accounting,
                )?;
                let id = prepared.id.clone();
                self.publish_prepared(prepared)?;
                Ok(Some(id))
            }
        }
    }

    /// Prepares the registry half of a snapshot transition without changing
    /// the current use. Attach capacity is reserved before the snapshot can publish.
    pub(crate) fn prepare_snapshot(
        &self,
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        snapshot: &SurfaceCommitSnapshot,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<PreparedBufferUseTransition, BufferUseRegistryError> {
        if self
            .owners
            .get(&surface)
            .is_some_and(|owner| owner != &client)
        {
            return Err(BufferUseRegistryError::ClientMismatch);
        }
        let current = self.current.get(&surface);
        if current.is_some_and(|(owner, _)| owner != &client) {
            return Err(BufferUseRegistryError::ClientMismatch);
        }
        let expected_current = current.map(|(_, id)| id.clone());
        match snapshot.buffer() {
            Some(buffer) => {
                let candidate =
                    BufferUseId::new(surface.clone(), snapshot.attachment_generation(), buffer)
                        .ok_or(BufferUseRegistryError::GenerationExhausted)?;
                if expected_current.as_ref() == Some(&candidate) {
                    return Ok(PreparedBufferUseTransition::Unchanged {
                        surface,
                        client,
                        expected_current,
                    });
                }
                let known_generation = self.last_generation.get(&surface).copied().unwrap_or(0);
                if snapshot.attachment_generation() <= known_generation {
                    return Err(BufferUseRegistryError::StaleSnapshot);
                }
                let prepared = self.prepare_attach(
                    surface,
                    client,
                    snapshot.attachment_generation(),
                    buffer.clone(),
                    accounting,
                )?;
                Ok(PreparedBufferUseTransition::Attach(prepared))
            }
            None => {
                let known_generation = self.last_generation.get(&surface).copied().unwrap_or(0);
                if snapshot.attachment_generation() != known_generation {
                    return Err(BufferUseRegistryError::StaleSnapshot);
                }
                Ok(PreparedBufferUseTransition::Detach {
                    surface,
                    client,
                    expected_current,
                    attachment_generation: snapshot.attachment_generation(),
                })
            }
        }
    }

    /// Publishes a prepared transition after the matching snapshot is visible.
    /// A stale token leaves the current record and all its leases untouched.
    pub(crate) fn publish_transition(
        &mut self,
        prepared: PreparedBufferUseTransition,
    ) -> Result<Option<BufferUseId>, BufferUseRegistryError> {
        match prepared {
            PreparedBufferUseTransition::Unchanged {
                surface,
                client,
                expected_current,
            } => {
                if self
                    .owners
                    .get(&surface)
                    .is_some_and(|owner| owner != &client)
                {
                    return Err(BufferUseRegistryError::ClientMismatch);
                }
                match self.current.get(&surface) {
                    Some((owner, id))
                        if owner == &client && Some(id) == expected_current.as_ref() =>
                    {
                        Ok(Some(id.clone()))
                    }
                    None if expected_current.is_none() => Ok(None),
                    Some((owner, _)) if owner != &client => {
                        Err(BufferUseRegistryError::ClientMismatch)
                    }
                    Some(_) | None => Err(BufferUseRegistryError::StaleSnapshot),
                }
            }
            PreparedBufferUseTransition::Detach {
                surface,
                client,
                expected_current,
                attachment_generation,
            } => {
                if self
                    .owners
                    .get(&surface)
                    .is_some_and(|owner| owner != &client)
                {
                    return Err(BufferUseRegistryError::ClientMismatch);
                }
                if self.last_generation.get(&surface).copied().unwrap_or(0) != attachment_generation
                {
                    return Err(BufferUseRegistryError::StaleSnapshot);
                }
                match self.current.get(&surface) {
                    Some((owner, id))
                        if owner == &client && Some(id) == expected_current.as_ref() => {}
                    None if expected_current.is_none() => return Ok(None),
                    Some((owner, _)) if owner != &client => {
                        return Err(BufferUseRegistryError::ClientMismatch);
                    }
                    _ => return Err(BufferUseRegistryError::StaleSnapshot),
                }
                if let Some((_, id)) = self.current.remove(&surface) {
                    if let Some(record) = self.records.get_mut(&id) {
                        record.retire();
                    }
                }
                self.collect_quiescent();
                Ok(None)
            }
            PreparedBufferUseTransition::Attach(prepared) => {
                self.publish_prepared(prepared).map(Some)
            }
        }
    }

    /// Reserves a new use before its surface snapshot is published.
    /// Dropping the returned value cancels the preparation and releases capacity.
    pub(crate) fn prepare_attach(
        &self,
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        attachment_generation: u64,
        buffer: WlBuffer,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<PreparedBufferUse, BufferUseRegistryError> {
        if self
            .owners
            .get(&surface)
            .is_some_and(|owner| owner != &client)
        {
            return Err(BufferUseRegistryError::ClientMismatch);
        }
        if self
            .current
            .get(&surface)
            .is_some_and(|(owner, _)| owner != &client)
        {
            return Err(BufferUseRegistryError::ClientMismatch);
        }
        if attachment_generation == 0
            || self
                .last_generation
                .get(&surface)
                .is_some_and(|last| *last >= attachment_generation)
        {
            return Err(BufferUseRegistryError::GenerationExhausted);
        }
        let id = BufferUseId::new(surface.clone(), attachment_generation, &buffer)
            .ok_or(BufferUseRegistryError::GenerationExhausted)?;
        let record = BufferUseRecord::new(id.clone(), client.clone(), accounting)?;
        Ok(PreparedBufferUse {
            surface,
            client,
            id,
            buffer,
            record,
        })
    }

    /// Publishes a previously reserved use and only then retires its predecessor.
    pub(crate) fn publish_prepared(
        &mut self,
        prepared: PreparedBufferUse,
    ) -> Result<BufferUseId, BufferUseRegistryError> {
        if self
            .owners
            .get(&prepared.surface)
            .is_some_and(|owner| owner != &prepared.client)
            || self
                .current
                .get(&prepared.surface)
                .is_some_and(|(owner, _)| owner != &prepared.client)
        {
            return Err(BufferUseRegistryError::ClientMismatch);
        }
        if self
            .last_generation
            .get(&prepared.surface)
            .is_some_and(|last| *last >= prepared.id.attachment_generation())
        {
            return Err(BufferUseRegistryError::GenerationExhausted);
        }
        self.owners
            .insert(prepared.surface.clone(), prepared.client.clone());
        self.last_generation.insert(
            prepared.surface.clone(),
            prepared.id.attachment_generation(),
        );
        if let Some((_, previous)) = self
            .current
            .insert(prepared.surface, (prepared.client, prepared.id.clone()))
        {
            if let Some(previous_record) = self.records.get_mut(&previous) {
                previous_record.retire();
            }
        }
        self.records.insert(prepared.id.clone(), prepared.record);
        self.collect_quiescent();
        Ok(prepared.id)
    }

    /// Closes one use to future consumer acquisitions without detaching it.
    /// Existing leases remain valid; the use becomes quiescent only after they drain.
    pub(crate) fn close_access(
        &mut self,
        id: &BufferUseId,
    ) -> Result<bool, BufferUseRegistryError> {
        let record = self
            .records
            .get_mut(id)
            .ok_or(BufferUseRegistryError::Record(
                BufferUseRecordError::UnknownLease,
            ))?;
        record.close_access();
        let quiescent = record.is_quiescent();
        self.collect_quiescent();
        Ok(quiescent)
    }

    /// Resolves the exact current use only when its attachment generation matches.
    pub(crate) fn current_id(
        &self,
        surface: &WaylandSurfaceId,
        attachment_generation: u64,
    ) -> Option<&BufferUseId> {
        self.current
            .get(surface)
            .map(|(_, id)| id)
            .filter(|id| id.attachment_generation() == attachment_generation)
    }

    /// Acquires a consumer lease for a currently registered or retained use.
    pub(crate) fn acquire(
        &mut self,
        id: &BufferUseId,
        domain: ConsumerDomain,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<ConsumerLeaseId, BufferUseRegistryError> {
        let record = self
            .records
            .get_mut(id)
            .ok_or(BufferUseRegistryError::Record(
                BufferUseRecordError::UnknownLease,
            ))?;
        record.acquire(domain, accounting).map_err(Into::into)
    }

    /// Completes one exact consumer lease and collects retired quiescent uses.
    pub(crate) fn complete(
        &mut self,
        lease: &ConsumerLeaseId,
        domain: ConsumerDomain,
    ) -> Result<(), BufferUseRegistryError> {
        let id = lease.buffer_use().clone();
        let record = self
            .records
            .get_mut(&id)
            .ok_or(BufferUseRegistryError::Record(
                BufferUseRecordError::UnknownLease,
            ))?;
        record.complete(lease, domain)?;
        self.collect_quiescent();
        Ok(())
    }

    /// Retires all current uses owned by a disconnected client.
    ///
    /// Existing leases remain registered. Disconnect is not evidence that a
    /// renderer or display consumer has stopped using the backing storage.
    pub(crate) fn retire_client(&mut self, client: &WaylandClientId) {
        let owned_surfaces = self
            .owners
            .iter()
            .filter_map(|(surface, owner)| (owner == client).then_some(surface.clone()))
            .collect::<Vec<_>>();
        for surface in owned_surfaces {
            if let Some((_, id)) = self.current.remove(&surface) {
                if let Some(record) = self.records.get_mut(&id) {
                    record.retire();
                }
            }
            // A disconnected client's surface identity can never be reused.
            // Historical records keep their own full identity while leases drain.
            self.last_generation.remove(&surface);
            self.owners.remove(&surface);
        }
        self.collect_quiescent();
    }

    /// Retires the current use of one destroyed surface without touching
    /// historical uses belonging to other surfaces.
    pub(crate) fn retire_surface(&mut self, surface: &WaylandSurfaceId) {
        if let Some((_, id)) = self.current.remove(surface) {
            if let Some(record) = self.records.get_mut(&id) {
                record.retire();
            }
        }
        self.last_generation.remove(surface);
        self.owners.remove(surface);
        self.collect_quiescent();
    }

    /// Synchronizes the registry with an applicable committed snapshot.
    /// The attachment generation, not commit generation, defines buffer use.
    pub(crate) fn apply_snapshot(
        &mut self,
        surface: WaylandSurfaceId,
        client: WaylandClientId,
        snapshot: &SurfaceCommitSnapshot,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<Option<BufferUseId>, BufferUseRegistryError> {
        let known_generation = self.last_generation.get(&surface).copied().unwrap_or(0);
        let transition = match snapshot.buffer() {
            Some(buffer) => {
                let candidate =
                    BufferUseId::new(surface.clone(), snapshot.attachment_generation(), buffer)
                        .ok_or(BufferUseRegistryError::GenerationExhausted)?;
                if self
                    .current
                    .get(&surface)
                    .is_some_and(|(_, current)| current == &candidate)
                {
                    BufferUseTransition::Unchanged
                } else {
                    if snapshot.attachment_generation() <= known_generation {
                        return Err(BufferUseRegistryError::StaleSnapshot);
                    }
                    BufferUseTransition::Attach(buffer.clone())
                }
            }
            None => {
                if snapshot.attachment_generation() != known_generation {
                    return Err(BufferUseRegistryError::StaleSnapshot);
                }
                BufferUseTransition::Detach
            }
        };
        self.apply(
            surface,
            client,
            snapshot.attachment_generation(),
            transition,
            accounting,
        )
    }

    /// Transfers each newly quiescent use to the resource-release coordinator.
    /// A use is reported once, including when it became quiescent during detach,
    /// replacement, client teardown or the final consumer completion.
    /// Peeks at pending quiescent uses without relinquishing queue ownership.
    /// The caller must acknowledge each item only after the resource coordinator
    /// has accepted the matching close transition.
    pub(crate) fn pending_quiescent_uses(&self) -> impl Iterator<Item = &BufferUseId> {
        self.quiescent_uses.iter()
    }

    /// Acknowledges one successfully transferred quiescent use.
    pub(crate) fn acknowledge_quiescent_use(&mut self, id: &BufferUseId) -> bool {
        if self.quiescent_uses.front() != Some(id) {
            return false;
        }
        self.quiescent_uses.pop_front();
        let is_current = self.current.values().any(|(_, current)| current == id);
        if !is_current
            && self
                .records
                .get(id)
                .is_some_and(BufferUseRecord::is_quiescent)
        {
            self.records.remove(id);
        }
        true
    }

    pub(crate) fn record_count(&self) -> usize {
        self.records.len()
    }

    fn collect_quiescent(&mut self) {
        // Export the transition before collection so the resource-level owner
        // can account for retired uses even when they have no outstanding leases.
        for (id, record) in &mut self.records {
            if record.mark_quiescence_reported() {
                self.quiescent_uses.push_back(id.clone());
            }
        }

        // Quiescent records stay accounted until the resource-release coordinator
        // accepts and acknowledges their close transition. This bounds pending
        // handoff work by the same use reservations as the registry itself.
    }
}
