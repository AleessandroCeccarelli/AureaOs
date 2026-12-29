// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread registry for applied buffer uses and their consumer leases.

use std::collections::HashMap;

use wayland_server::protocol::wl_buffer::WlBuffer;

use crate::WaylandClientId;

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
    Record(BufferUseRecordError),
}

impl From<BufferUseRecordError> for BufferUseRegistryError {
    fn from(error: BufferUseRecordError) -> Self {
        Self::Record(error)
    }
}

/// Tracks the current applied use per surface and retired uses awaiting leases.
///
/// All methods are intended to be called by the Wayland owner thread. Consumer
/// completions are matched against the complete BufferUseId and lease token;
/// this registry never infers completion from surface or client destruction.
#[derive(Default)]
pub(crate) struct BufferUseRegistry {
    current: HashMap<crate::core::surface::WaylandSurfaceId, (WaylandClientId, BufferUseId)>,
    generations: HashMap<crate::core::surface::WaylandSurfaceId, u64>,
    records: HashMap<BufferUseId, BufferUseRecord>,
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
        surface: crate::core::surface::WaylandSurfaceId,
        client: WaylandClientId,
        transition: BufferUseTransition,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<Option<BufferUseId>, BufferUseRegistryError> {
        match transition {
            BufferUseTransition::Unchanged => Ok(self.current.get(&surface).map(|(_, id)| id.clone())),
            BufferUseTransition::Detach => {
                if let Some((_, previous)) = self.current.remove(&surface) {
                    if let Some(record) = self.records.get_mut(&previous) {
                        record.retire();
                    }
                }
                self.collect_quiescent();
                Ok(None)
            }
            BufferUseTransition::Attach(buffer) => {
                let generation = self
                    .generations
                    .get(&surface)
                    .copied()
                    .unwrap_or_default()
                    .checked_add(1)
                    .ok_or(BufferUseRegistryError::GenerationExhausted)?;
                let id = BufferUseId::new(surface.clone(), generation, &buffer)
                    .ok_or(BufferUseRegistryError::GenerationExhausted)?;
                let record = BufferUseRecord::new(id.clone(), client.clone(), accounting)?;

                // Commit the generation only after capacity reservation and
                // record construction have both succeeded.
                self.generations.insert(surface.clone(), generation);
                if let Some((_, previous)) = self.current.insert(surface, (client, id.clone())) {
                    if let Some(previous_record) = self.records.get_mut(&previous) {
                        previous_record.retire();
                    }
                }
                self.records.insert(id.clone(), record);
                self.collect_quiescent();
                Ok(Some(id))
            }
        }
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
            .ok_or(BufferUseRegistryError::Record(BufferUseRecordError::UnknownLease))?;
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
            .ok_or(BufferUseRegistryError::Record(BufferUseRecordError::UnknownLease))?;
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
            .current
            .iter()
            .filter_map(|(surface, (owner, _))| (owner == client).then_some(surface.clone()))
            .collect::<Vec<_>>();
        for surface in owned_surfaces {
            if let Some((_, id)) = self.current.remove(&surface) {
                if let Some(record) = self.records.get_mut(&id) {
                    record.retire();
                }
            }
        }
        self.collect_quiescent();
    }

    /// Retires the current use of one destroyed surface without touching
    /// historical uses belonging to other surfaces.
    pub(crate) fn retire_surface(
        &mut self,
        surface: &crate::core::surface::WaylandSurfaceId,
    ) {
        if let Some((_, id)) = self.current.remove(surface) {
            if let Some(record) = self.records.get_mut(&id) {
                record.retire();
            }
        }
        self.collect_quiescent();
    }

    pub(crate) fn record_count(&self) -> usize {
        self.records.len()
    }

    fn collect_quiescent(&mut self) {
        self.records.retain(|_, record| !record.is_quiescent());
    }
}
