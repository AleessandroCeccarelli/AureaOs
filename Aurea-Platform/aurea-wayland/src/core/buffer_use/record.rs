// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks one committed buffer use and its bounded consumer leases.

use std::collections::HashMap;

use crate::WaylandClientId;

use super::{
    BufferUseAccounting, BufferUseAccountingError, BufferUseId, BufferUseReservation,
    BufferUseResource, ConsumerDomain, ConsumerLeaseId,
};

/// A lifecycle error raised while acquiring or completing a consumer lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferUseRecordError {
    AccessClosed,
    SequenceExhausted,
    UnknownLease,
    ConsumerMismatch,
    Accounting(BufferUseAccountingError),
}

impl From<BufferUseAccountingError> for BufferUseRecordError {
    fn from(error: BufferUseAccountingError) -> Self {
        Self::Accounting(error)
    }
}

struct LeaseRecord {
    domain: ConsumerDomain,
    _reservation: std::sync::Arc<BufferUseReservation>,
}

/// Owns the logical lease ledger for one applied buffer attachment.
///
/// The use reservation lives for the record's full lifetime. Each consumer
/// lease owns a separate reservation until that exact lease is completed.
/// Closing access blocks new acquisitions but never discards outstanding leases.
pub(crate) struct BufferUseRecord {
    id: BufferUseId,
    client: WaylandClientId,
    next_sequence: Option<u64>,
    leases: HashMap<ConsumerLeaseId, LeaseRecord>,
    _reservation: std::sync::Arc<BufferUseReservation>,
    access_closed: bool,
    quiescence_reported: bool,
}

impl BufferUseRecord {
    /// Creates a record only after its per-client and global capacity is booked.
    pub(crate) fn new(
        id: BufferUseId,
        client: WaylandClientId,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<Self, BufferUseRecordError> {
        let reservation = accounting.reserve(client.clone(), BufferUseResource::Use)?;
        Ok(Self {
            id,
            client,
            next_sequence: Some(1),
            leases: HashMap::new(),
            _reservation: reservation,
            access_closed: false,
            quiescence_reported: false,
        })
    }

    pub(crate) fn id(&self) -> &BufferUseId {
        &self.id
    }

    /// Acquires a lease, reserving capacity before publishing its identity.
    ///
    /// Sequence allocation never wraps. Failed reservations do not consume a
    /// sequence, and after issuing u64::MAX no further identity can be issued.
    pub(crate) fn acquire(
        &mut self,
        domain: ConsumerDomain,
        accounting: &std::sync::Arc<BufferUseAccounting>,
    ) -> Result<ConsumerLeaseId, BufferUseRecordError> {
        if self.access_closed {
            return Err(BufferUseRecordError::AccessClosed);
        }

        let sequence = self
            .next_sequence
            .ok_or(BufferUseRecordError::SequenceExhausted)?;
        let reservation = accounting.reserve(self.client.clone(), BufferUseResource::Lease)?;
        let lease = ConsumerLeaseId::new(self.id.clone(), sequence)
            .ok_or(BufferUseRecordError::SequenceExhausted)?;

        self.next_sequence = sequence.checked_add(1);
        let previous = self.leases.insert(
            lease.clone(),
            LeaseRecord {
                domain,
                _reservation: reservation,
            },
        );
        debug_assert!(previous.is_none());

        Ok(lease)
    }

    /// Completes exactly one outstanding lease from its owning consumer.
    ///
    /// A mismatched domain leaves the lease and its reservation untouched.
    /// Unknown, duplicate and late completions cannot change accounting.
    pub(crate) fn complete(
        &mut self,
        lease: &ConsumerLeaseId,
        domain: ConsumerDomain,
    ) -> Result<(), BufferUseRecordError> {
        if lease.buffer_use() != &self.id {
            return Err(BufferUseRecordError::UnknownLease);
        }

        match self.leases.get(lease) {
            Some(record) if record.domain == domain => {
                self.leases.remove(lease);
                Ok(())
            }
            Some(_) => Err(BufferUseRecordError::ConsumerMismatch),
            None => Err(BufferUseRecordError::UnknownLease),
        }
    }

    /// Closes this use to new acquisitions while existing consumers finish.
    /// This is independent of whether the surface still has the buffer attached.
    pub(crate) fn close_access(&mut self) {
        self.access_closed = true;
    }

    /// Surface retirement also closes access; it does not cancel leases.
    pub(crate) fn retire(&mut self) {
        self.close_access();
    }

    /// True only when access is closed and no consumer lease remains.
    pub(crate) fn is_quiescent(&self) -> bool {
        self.access_closed && self.leases.is_empty()
    }

    /// Marks the quiescent transition as exported to the owner-thread queue.
    pub(crate) fn mark_quiescence_reported(&mut self) -> bool {
        if !self.is_quiescent() || self.quiescence_reported {
            return false;
        }
        self.quiescence_reported = true;
        true
    }

    pub(crate) fn outstanding_leases(&self) -> usize {
        self.leases.len()
    }
}
