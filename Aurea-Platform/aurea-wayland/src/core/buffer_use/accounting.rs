// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client and display-wide accounting for live buffer-use resources.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

use crate::WaylandClientId;

use super::limits::BufferUseLimits;

/// Resource class whose lifetime is charged to a client and the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferUseResource {
    Use,
    Lease,
}

/// Capacity failure for a buffer-use resource reservation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferUseAccountingError {
    InvalidLimits,
    ClientLimitExceeded,
    GlobalLimitExceeded,
}

#[derive(Clone, Copy, Debug, Default)]
struct Usage {
    uses: usize,
    leases: usize,
}

impl Usage {
    fn count(self, resource: BufferUseResource) -> usize {
        match resource {
            BufferUseResource::Use => self.uses,
            BufferUseResource::Lease => self.leases,
        }
    }

    fn increment(&mut self, resource: BufferUseResource) {
        match resource {
            BufferUseResource::Use => self.uses += 1,
            BufferUseResource::Lease => self.leases += 1,
        }
    }

    fn decrement(&mut self, resource: BufferUseResource) {
        match resource {
            BufferUseResource::Use => self.uses = self.uses.saturating_sub(1),
            BufferUseResource::Lease => self.leases = self.leases.saturating_sub(1),
        }
    }
}

/// Shared bounded accounting. Reservations return capacity only when dropped.
#[derive(Debug)]
pub(crate) struct BufferUseAccounting {
    limits: BufferUseLimits,
    clients: Mutex<HashMap<WaylandClientId, Usage>>,
    global: Mutex<Usage>,
}

impl BufferUseAccounting {
    pub(crate) fn new(limits: BufferUseLimits) -> Result<Arc<Self>, BufferUseAccountingError> {
        if !limits.is_valid() {
            return Err(BufferUseAccountingError::InvalidLimits);
        }

        Ok(Arc::new(Self {
            limits,
            clients: Mutex::new(HashMap::new()),
            global: Mutex::new(Usage::default()),
        }))
    }

    /// Reserves one record before the corresponding resource is accepted.
    ///
    /// Lock ordering is always client map then global counter. On any capacity
    /// failure neither counter is changed.
    pub(crate) fn reserve(
        self: &Arc<Self>,
        client: WaylandClientId,
        resource: BufferUseResource,
    ) -> Result<Arc<BufferUseReservation>, BufferUseAccountingError> {
        let mut clients = self
            .clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut global = self
            .global
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let client_count = clients
            .get(&client)
            .copied()
            .unwrap_or_default()
            .count(resource);
        let global_count = global.count(resource);
        let (client_limit, global_limit) = match resource {
            BufferUseResource::Use => {
                (self.limits.max_uses_per_client, self.limits.max_uses_global)
            }
            BufferUseResource::Lease => (
                self.limits.max_leases_per_client,
                self.limits.max_leases_global,
            ),
        };

        if client_count >= client_limit {
            return Err(BufferUseAccountingError::ClientLimitExceeded);
        }
        if global_count >= global_limit {
            return Err(BufferUseAccountingError::GlobalLimitExceeded);
        }

        clients
            .entry(client.clone())
            .or_default()
            .increment(resource);
        global.increment(resource);
        drop(global);
        drop(clients);

        Ok(Arc::new(BufferUseReservation {
            accounting: Arc::downgrade(self),
            client,
            resource,
        }))
    }

    /// Current client usage for one resource class.
    pub(crate) fn client_usage(
        &self,
        client: &WaylandClientId,
        resource: BufferUseResource,
    ) -> usize {
        self.clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(client)
            .copied()
            .unwrap_or_default()
            .count(resource)
    }

    /// Current display-wide usage for one resource class.
    pub(crate) fn global_usage(&self, resource: BufferUseResource) -> usize {
        self.global
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .count(resource)
    }

    fn release(&self, client: &WaylandClientId, resource: BufferUseResource) {
        let mut clients = self
            .clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut global = self
            .global
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(usage) = clients.get_mut(client) {
            usage.decrement(resource);
            if usage.uses == 0 && usage.leases == 0 {
                clients.remove(client);
            }
        }
        global.decrement(resource);
    }
}

/// RAII capacity token held for the complete lifetime of one record.
#[derive(Debug)]
pub(crate) struct BufferUseReservation {
    accounting: Weak<BufferUseAccounting>,
    client: WaylandClientId,
    resource: BufferUseResource,
}

impl Drop for BufferUseReservation {
    fn drop(&mut self) {
        if let Some(accounting) = self.accounting.upgrade() {
            accounting.release(&self.client, self.resource);
        }
    }
}
