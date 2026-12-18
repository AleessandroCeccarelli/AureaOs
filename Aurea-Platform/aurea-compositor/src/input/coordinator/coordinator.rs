// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns interaction sequence lifetime and prevents mid-sequence retargeting.

use std::collections::HashMap;

use super::{InteractionKey, InteractionOwner, InputSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveInteraction {
    source: InputSource,
    owner: InteractionOwner,
}

/// Failure returned when a provider reports an invalid sequence transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinatorError {
    AlreadyActive,
    NotActive,
    SourceMismatch,
}

/// Coordinates ownership across mouse, touchpad, pen and touchscreen inputs.
///
/// This layer deliberately does not emit Wayland protocol events. Provider
/// adapters retain native pointer, touch and tablet delivery independently.
#[derive(Debug, Default)]
pub struct InteractionCoordinator {
    active: HashMap<InteractionKey, ActiveInteraction>,
}

impl InteractionCoordinator {
    /// Creates an empty coordinator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Claims a sequence exactly once. Ownership cannot change before it ends.
    pub fn begin(
        &mut self,
        key: InteractionKey,
        source: InputSource,
        owner: InteractionOwner,
    ) -> Result<(), CoordinatorError> {
        if self.active.contains_key(&key) {
            return Err(CoordinatorError::AlreadyActive);
        }
        self.active.insert(key, ActiveInteraction { source, owner });
        Ok(())
    }

    /// Confirms that an update belongs to the original provider and owner.
    pub fn update(
        &self,
        key: InteractionKey,
        source: InputSource,
    ) -> Result<InteractionOwner, CoordinatorError> {
        let active = self.active.get(&key).ok_or(CoordinatorError::NotActive)?;
        if active.source != source {
            return Err(CoordinatorError::SourceMismatch);
        }
        Ok(active.owner)
    }

    /// Completes a sequence and returns its original owner.
    pub fn finish(
        &mut self,
        key: InteractionKey,
        source: InputSource,
    ) -> Result<InteractionOwner, CoordinatorError> {
        let active = self.active.get(&key).ok_or(CoordinatorError::NotActive)?;
        if active.source != source {
            return Err(CoordinatorError::SourceMismatch);
        }
        let owner = active.owner;
        self.active.remove(&key);
        Ok(owner)
    }

    /// Cancels every active sequence belonging to a disconnected device.
    pub fn cancel_device(&mut self, device: aurea_desktop_api::input::InputDeviceId) -> usize {
        let before = self.active.len();
        self.active.retain(|key, _| key.device != device);
        before - self.active.len()
    }

    /// Cancels all active sequences when the input session is suspended.
    pub fn cancel_all(&mut self) -> usize {
        let count = self.active.len();
        self.active.clear();
        count
    }

    /// Returns the number of currently owned sequences.
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Returns whether a sequence is currently registered.
    pub fn contains(&self, key: InteractionKey) -> bool {
        self.active.contains_key(&key)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/input/coordinator/coordinator_tests.rs"]
mod tests;
