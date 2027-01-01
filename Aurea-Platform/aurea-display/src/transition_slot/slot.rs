// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single-owner slot that prevents overlapping route transitions per device.

use aurea_drm::DrmDeviceIdentity;
use aurea_kms::KmsGenerationAuthority;

use crate::{
    DisplayPreparedKmsScanoutTransition, DisplayPreparedResources, DisplayRouteTransitionPlan,
};

use super::{
    DisplayTransitionIdentity, DisplayTransitionRecord, DisplayTransitionSlotError,
    DisplayTransitionState,
};

/// Serializes topology transitions for one DRM device incarnation.
///
/// The slot is confined to the Display/compositor owner thread. It owns the
/// immutable route plan and the opaque prepared-resource bundle supplied by
/// the concrete resource owner. DRM descriptors and session registrations
/// remain outside the slot.
#[derive(Debug)]
pub struct DisplayTransitionSlot<R = ()> {
    device: DrmDeviceIdentity,
    next_sequence: u64,
    active: Option<DisplayTransitionRecord<R>>,
}

impl<R> DisplayTransitionSlot<R> {
    pub const fn new(device: DrmDeviceIdentity) -> Self {
        Self {
            device,
            next_sequence: 1,
            active: None,
        }
    }

    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn is_idle(&self) -> bool {
        self.active.is_none()
    }
    pub fn active(&self) -> Option<&DisplayTransitionRecord<R>> {
        self.active.as_ref()
    }
    pub(crate) fn active_mut(&mut self) -> Option<&mut DisplayTransitionRecord<R>> {
        self.active.as_mut()
    }

    /// Admits exactly one immutable plan for the currently active device
    /// generation. A completed record must be explicitly released before a
    /// subsequent plan can be admitted.
    pub fn begin(
        &mut self,
        generations: &KmsGenerationAuthority,
        plan: DisplayRouteTransitionPlan,
    ) -> Result<DisplayTransitionIdentity, DisplayTransitionSlotError> {
        if plan.device_scope() != Some(self.device) {
            return Err(DisplayTransitionSlotError::PlanDeviceMismatch {
                expected: self.device,
                actual: plan.device_scope(),
            });
        }
        if let Some(active) = self.active.as_ref() {
            return Err(DisplayTransitionSlotError::Busy(active.identity()));
        }
        let device_generation = generations
            .active_device_generation()
            .ok_or(DisplayTransitionSlotError::DeviceNotActive)?;
        let sequence = self.next_sequence;
        let next_sequence = sequence
            .checked_add(1)
            .ok_or(DisplayTransitionSlotError::SequenceExhausted)?;
        let identity = DisplayTransitionIdentity::new(self.device, device_generation, sequence);
        self.active = Some(DisplayTransitionRecord::new(identity, plan));
        self.next_sequence = next_sequence;
        Ok(identity)
    }

    /// Installs the complete resource bundle and advances Planned to Prepared.
    /// The bundle must match every addition/reconfiguration in the immutable plan.
    pub fn mark_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        resources: DisplayPreparedResources<R>,
    ) -> Result<(), DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if active.state() != DisplayTransitionState::Planned {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Prepared,
            });
        }
        resources
            .matches_plan(identity, active.plan())
            .map_err(DisplayTransitionSlotError::PreparedResources)?;
        let active = self
            .active
            .as_mut()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        active.install_prepared_resources(resources);
        Ok(())
    }

    /// Installs the complete group-aware KMS owner after matching it against
    /// the immutable plan admitted by this slot.
    pub fn mark_group_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        resources: DisplayPreparedKmsScanoutTransition,
    ) -> Result<(), DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if active.state() != DisplayTransitionState::Planned {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Prepared,
            });
        }
        if !resources.matches_plan(identity, active.plan()) {
            return Err(DisplayTransitionSlotError::GroupPreparedResourcesMismatch);
        }
        let active = self
            .active
            .as_mut()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        active.install_prepared_scanout_transition(resources);
        Ok(())
    }

    /// Discards a Planned or Prepared transition before KMS accepts a request.
    /// The returned record retains any prepared resources for explicit cleanup.
    pub fn abort_unsubmitted(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<DisplayTransitionRecord<R>, DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if !matches!(
            active.state(),
            DisplayTransitionState::Planned | DisplayTransitionState::Prepared
        ) {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Completed,
            });
        }
        self.active
            .take()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)
    }

    pub fn mark_submitted(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::Submitted)
    }

    pub fn mark_confirmed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::Confirmed)
    }

    pub fn mark_published(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::Published)
    }

    pub fn mark_resources_committed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::ResourcesCommitted)
    }

    pub fn begin_retiring(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::Retiring)
    }

    pub fn mark_completed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        self.advance(identity, DisplayTransitionState::Completed)
    }

    /// Retains an accepted transition when completion cannot be proven. An
    /// unresolved slot blocks all later transitions and device shutdown.
    pub fn mark_unresolved(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if !matches!(
            active.state(),
            DisplayTransitionState::Submitted
                | DisplayTransitionState::Confirmed
                | DisplayTransitionState::Published
                | DisplayTransitionState::ResourcesCommitted
                | DisplayTransitionState::Retiring
        ) {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Unresolved,
            });
        }
        let active = self
            .active
            .as_mut()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        active.set_state(DisplayTransitionState::Unresolved);
        Ok(())
    }

    /// Transfers an Unresolved record to the Display recovery queue only
    /// after its external staged resources have been captured by that owner.
    pub fn take_unresolved(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<DisplayTransitionRecord<R>, DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if active.state() != DisplayTransitionState::Unresolved {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Unresolved,
            });
        }
        self.active
            .take()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)
    }

    /// Releases the slot only after every retirement boundary has completed.
    /// Unresolved and merely submitted transitions remain retained.
    pub fn release_completed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<DisplayTransitionRecord<R>, DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        if active.state() != DisplayTransitionState::Completed {
            return Err(DisplayTransitionSlotError::InvalidState {
                current: active.state(),
                requested: DisplayTransitionState::Completed,
            });
        }
        self.active
            .take()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)
    }

    fn advance(
        &mut self,
        identity: DisplayTransitionIdentity,
        requested: DisplayTransitionState,
    ) -> Result<(), DisplayTransitionSlotError> {
        let active = self
            .active
            .as_ref()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        Self::validate_identity(active, identity)?;
        let current = active.state();
        let valid = matches!(
            (current, requested),
            (
                DisplayTransitionState::Prepared,
                DisplayTransitionState::Submitted
            ) | (
                DisplayTransitionState::Submitted,
                DisplayTransitionState::Confirmed
            ) | (
                DisplayTransitionState::Confirmed,
                DisplayTransitionState::Published
            ) | (
                DisplayTransitionState::Published,
                DisplayTransitionState::ResourcesCommitted
            ) | (
                DisplayTransitionState::ResourcesCommitted,
                DisplayTransitionState::Retiring
            ) | (
                DisplayTransitionState::Retiring,
                DisplayTransitionState::Completed
            )
        );
        if !valid {
            return Err(DisplayTransitionSlotError::InvalidState { current, requested });
        }
        let active = self
            .active
            .as_mut()
            .ok_or(DisplayTransitionSlotError::NoActiveTransition)?;
        active.set_state(requested);
        Ok(())
    }

    fn validate_identity(
        active: &DisplayTransitionRecord<R>,
        requested: DisplayTransitionIdentity,
    ) -> Result<(), DisplayTransitionSlotError> {
        let expected = active.identity();
        if requested.device_generation() != expected.device_generation() {
            return Err(DisplayTransitionSlotError::DeviceGenerationMismatch {
                expected: expected.device_generation(),
                actual: requested.device_generation(),
            });
        }
        if requested != expected {
            return Err(DisplayTransitionSlotError::StaleIdentity);
        }
        Ok(())
    }
}
