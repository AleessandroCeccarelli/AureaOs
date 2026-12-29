// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks the consumer leases held by one committed buffer use.

use std::collections::HashMap;

use super::{BufferUseId, ConsumerDomain, ConsumerLeaseId};

/// A lifecycle error raised while acquiring or completing a consumer lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferUseRecordError {
    /// The attachment is retired and cannot accept new consumers.
    Retiring,
    /// The per-use lease sequence space has been exhausted.
    SequenceExhausted,
    /// The supplied lease is not currently outstanding for this buffer use.
    UnknownLease,
    /// The lease belongs to a different consumer domain.
    ConsumerMismatch,
}

/// Owns the logical lease ledger for one applied buffer attachment.
///
/// Retiring prevents new acquisitions but deliberately preserves outstanding
/// leases. A record is quiescent only after retirement and exact completion of
/// every lease; quiescence alone does not emit wl_buffer.release.
pub(crate) struct BufferUseRecord {
    id: BufferUseId,
    next_sequence: Option<u64>,
    leases: HashMap<ConsumerLeaseId, ConsumerDomain>,
    retiring: bool,
}

impl BufferUseRecord {
    pub(crate) fn new(id: BufferUseId) -> Self {
        Self {
            id,
            next_sequence: Some(1),
            leases: HashMap::new(),
            retiring: false,
        }
    }

    pub(crate) fn id(&self) -> &BufferUseId {
        &self.id
    }

    /// Acquires a lease for a consumer while this attachment is current.
    ///
    /// Sequence allocation never wraps: after issuing u64::MAX, subsequent
    /// acquisitions fail rather than risk reusing an identity.
    pub(crate) fn acquire(
        &mut self,
        domain: ConsumerDomain,
    ) -> Result<ConsumerLeaseId, BufferUseRecordError> {
        if self.retiring {
            return Err(BufferUseRecordError::Retiring);
        }

        let sequence = self
            .next_sequence
            .ok_or(BufferUseRecordError::SequenceExhausted)?;
        let lease = ConsumerLeaseId::new(self.id.clone(), sequence)
            .ok_or(BufferUseRecordError::SequenceExhausted)?;

        self.next_sequence = sequence.checked_add(1);
        let previous = self.leases.insert(lease.clone(), domain);
        debug_assert!(previous.is_none());

        Ok(lease)
    }

    /// Completes exactly one outstanding lease from its owning consumer.
    ///
    /// A mismatched domain leaves the lease outstanding. Unknown, duplicate,
    /// and late completions are rejected without changing the ledger.
    pub(crate) fn complete(
        &mut self,
        lease: &ConsumerLeaseId,
        domain: ConsumerDomain,
    ) -> Result<(), BufferUseRecordError> {
        if lease.buffer_use() != &self.id {
            return Err(BufferUseRecordError::UnknownLease);
        }

        match self.leases.get(lease) {
            Some(owner) if *owner == domain => {
                self.leases.remove(lease);
                Ok(())
            }
            Some(_) => Err(BufferUseRecordError::ConsumerMismatch),
            None => Err(BufferUseRecordError::UnknownLease),
        }
    }

    /// Stops new acquisitions while allowing existing consumers to finish.
    pub(crate) fn retire(&mut self) {
        self.retiring = true;
    }

    pub(crate) fn is_retiring(&self) -> bool {
        self.retiring
    }

    /// True only when this use is retired and no consumer lease remains.
    pub(crate) fn is_quiescent(&self) -> bool {
        self.retiring && self.leases.is_empty()
    }

    pub(crate) fn outstanding_leases(&self) -> usize {
        self.leases.len()
    }
}
