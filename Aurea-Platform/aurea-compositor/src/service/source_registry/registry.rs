// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread registration and teardown of non-Wayland Calloop sources.

use std::collections::HashMap;

use calloop::{EventSource, LoopHandle, RegistrationToken};

use super::{CompositorSourceId, CompositorSourceRegistryError};

/// Owns every domain-source token registered through the compositor runtime.
///
/// The registry stores only Calloop registration identities. Event sources
/// and their callbacks remain owned by Calloop and by their domain closures.
pub(super) struct SourceRegistry {
    registrations: HashMap<CompositorSourceId, RegistrationToken>,
    next_id: u64,
    closed: bool,
}

impl SourceRegistry {
    pub(super) fn new() -> Self {
        Self {
            registrations: HashMap::new(),
            next_id: 1,
            closed: false,
        }
    }

    pub(super) fn register<State, S, F>(
        &mut self,
        handle: &LoopHandle<'_, State>,
        source: S,
        callback: F,
    ) -> Result<CompositorSourceId, CompositorSourceRegistryError>
    where
        State: 'static,
        S: EventSource + 'static,
        F: FnMut(S::Event, &mut S::Metadata, &mut State) -> S::Ret + 'static,
    {
        if self.closed {
            return Err(CompositorSourceRegistryError::Closed);
        }

        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or(CompositorSourceRegistryError::IdentifierExhausted)?;
        let token = handle
            .insert_source(source, callback)
            .map_err(|_| CompositorSourceRegistryError::InsertFailed)?;
        let id = CompositorSourceId::new(self.next_id);

        self.next_id = next_id;
        self.registrations.insert(id, token);
        Ok(id)
    }

    pub(super) fn unregister<State>(
        &mut self,
        handle: &LoopHandle<'_, State>,
        id: CompositorSourceId,
    ) -> Result<(), CompositorSourceRegistryError> {
        let token = self
            .registrations
            .remove(&id)
            .ok_or(CompositorSourceRegistryError::UnknownRegistration)?;
        handle.remove(token);
        Ok(())
    }

    /// Closes registration before removing all remaining sources.
    pub(super) fn close<State>(&mut self, handle: &LoopHandle<'_, State>) {
        self.closed = true;
        for (_, token) in self.registrations.drain() {
            handle.remove(token);
        }
    }

    pub(super) fn len(&self) -> usize {
        self.registrations.len()
    }
}
