// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread registration and teardown of non-Wayland Calloop sources.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use calloop::{EventSource, LoopHandle, RegistrationToken};

use super::{CompositorSourceId, CompositorSourceRegistryError};

struct RegistryState {
    registrations: HashMap<CompositorSourceId, RegistrationToken>,
    next_id: u64,
    closed: bool,
}

/// Narrow owner-thread capability for managing sources on one compositor loop.
///
/// This deliberately does not expose the underlying LoopHandle or Calloop
/// tokens. Calloop's handle is not Send/Sync, so this capability cannot be
/// transferred to another thread.
pub struct CompositorSourceControl<State: 'static> {
    handle: LoopHandle<'static, State>,
    state: Rc<RefCell<RegistryState>>,
}

impl<State: 'static> Clone for CompositorSourceControl<State> {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
            state: Rc::clone(&self.state),
        }
    }
}

impl<State: 'static> CompositorSourceControl<State> {
    /// Registers a concrete source on the compositor's existing loop.
    pub fn register_source<S, F>(
        &self,
        source: S,
        callback: F,
    ) -> Result<CompositorSourceId, CompositorSourceRegistryError>
    where
        S: EventSource + 'static,
        F: FnMut(S::Event, &mut S::Metadata, &mut State) -> S::Ret + 'static,
    {
        let mut state = self
            .state
            .try_borrow_mut()
            .map_err(|_| CompositorSourceRegistryError::BorrowConflict)?;
        if state.closed {
            return Err(CompositorSourceRegistryError::Closed);
        }

        let next_id = state
            .next_id
            .checked_add(1)
            .ok_or(CompositorSourceRegistryError::IdentifierExhausted)?;
        let token = self
            .handle
            .insert_source(source, callback)
            .map_err(|_| CompositorSourceRegistryError::InsertFailed)?;
        let id = CompositorSourceId::new(state.next_id);

        state.next_id = next_id;
        state.registrations.insert(id, token);
        Ok(id)
    }

    /// Explicitly removes one registration owned by this runtime.
    pub fn unregister_source(
        &self,
        id: CompositorSourceId,
    ) -> Result<(), CompositorSourceRegistryError> {
        let token = {
            let mut state = self
                .state
                .try_borrow_mut()
                .map_err(|_| CompositorSourceRegistryError::BorrowConflict)?;
            state
                .registrations
                .remove(&id)
                .ok_or(CompositorSourceRegistryError::UnknownRegistration)?
        };

        self.handle.remove(token);
        Ok(())
    }

    /// Returns the number of domain sources still registered on this loop.
    pub fn registered_source_count(&self) -> Result<usize, CompositorSourceRegistryError> {
        let state = self
            .state
            .try_borrow()
            .map_err(|_| CompositorSourceRegistryError::BorrowConflict)?;
        Ok(state.registrations.len())
    }
}

/// Service-owned root of the source-control capability.
pub(in crate::service) struct SourceRegistry {
    state: Rc<RefCell<RegistryState>>,
}

impl SourceRegistry {
    pub(in crate::service) fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(RegistryState {
                registrations: HashMap::new(),
                next_id: 1,
                closed: false,
            })),
        }
    }

    pub(in crate::service) fn control<State: 'static>(
        &self,
        handle: &LoopHandle<'static, State>,
    ) -> CompositorSourceControl<State> {
        CompositorSourceControl {
            handle: handle.clone(),
            state: Rc::clone(&self.state),
        }
    }

    /// Closes registration before removing all remaining sources.
    pub(in crate::service) fn close<State: 'static>(
        &self,
        handle: &LoopHandle<'static, State>,
    ) {
        let tokens = {
            let mut state = self.state.borrow_mut();
            state.closed = true;
            state
                .registrations
                .drain()
                .map(|(_, token)| token)
                .collect::<Vec<_>>()
        };

        for token in tokens {
            handle.remove(token);
        }
    }
}
