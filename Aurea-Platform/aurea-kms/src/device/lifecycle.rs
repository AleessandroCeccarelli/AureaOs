// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned DRM device resource lifecycle.
//!
//! This service records whether a DRM device may be closed or reopened. It
//! deliberately owns no file descriptors, kernel handles, renderers or
//! compositor objects; platform owners report their acquisition and release
//! of resources through this state machine.

use std::{collections::BTreeMap, error::Error, fmt};

/// Runtime resource classes whose lifetime depends on an opened DRM device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrmDeviceResource {
    EventNotifier,
    KmsSurface,
    GbmAllocator,
    Renderer,
    Framebuffer,
}

/// Lifecycle phase of one DRM device registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmDevicePhase {
    Closed,
    Open,
    Paused,
    Removing,
}

/// Invalid resource-lifecycle transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmDeviceLifecycleError {
    AlreadyOpen,
    NotOpen,
    NotPaused,
    ResourcesStillOwned(Vec<(DrmDeviceResource, usize)>),
    ResourceNotOwned(DrmDeviceResource),
    ResourceCountExhausted(DrmDeviceResource),
}

impl fmt::Display for DrmDeviceLifecycleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyOpen => formatter.write_str("DRM device is already open"),
            Self::NotOpen => formatter.write_str("DRM device is not open"),
            Self::NotPaused => formatter.write_str("DRM device is not paused"),
            Self::ResourcesStillOwned(resources) => {
                write!(
                    formatter,
                    "DRM device still has dependent resources: {resources:?}"
                )
            }
            Self::ResourceNotOwned(resource) => {
                write!(formatter, "DRM device does not own resource {resource:?}")
            }
            Self::ResourceCountExhausted(resource) => {
                write!(formatter, "DRM resource count exhausted for {resource:?}")
            }
        }
    }
}

impl Error for DrmDeviceLifecycleError {}

/// Tracks the dependent owners that must be released before a device closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmDeviceLifecycle {
    phase: DrmDevicePhase,
    resources: BTreeMap<DrmDeviceResource, usize>,
    generation: u64,
}

impl Default for DrmDeviceLifecycle {
    fn default() -> Self {
        Self {
            phase: DrmDevicePhase::Closed,
            resources: BTreeMap::new(),
            generation: 0,
        }
    }
}

impl DrmDeviceLifecycle {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn phase(&self) -> DrmDevicePhase {
        self.phase
    }

    /// Monotonically increases for every successful open, preventing stale
    /// callbacks from a previous device registration being treated as current.
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn resource_count(&self, resource: DrmDeviceResource) -> usize {
        self.resources.get(&resource).copied().unwrap_or(0)
    }

    pub fn open(&mut self) -> Result<u64, DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Closed {
            return Err(DrmDeviceLifecycleError::AlreadyOpen);
        }
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(DrmDeviceLifecycleError::AlreadyOpen)?;
        self.phase = DrmDevicePhase::Open;
        Ok(self.generation)
    }

    pub fn acquire(&mut self, resource: DrmDeviceResource) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Open {
            return Err(DrmDeviceLifecycleError::NotOpen);
        }
        let count = self.resources.entry(resource).or_default();
        *count = count
            .checked_add(1)
            .ok_or(DrmDeviceLifecycleError::ResourceCountExhausted(resource))?;
        Ok(())
    }

    pub fn release(&mut self, resource: DrmDeviceResource) -> Result<(), DrmDeviceLifecycleError> {
        let count = self
            .resources
            .get_mut(&resource)
            .ok_or(DrmDeviceLifecycleError::ResourceNotOwned(resource))?;
        if *count == 0 {
            return Err(DrmDeviceLifecycleError::ResourceNotOwned(resource));
        }
        *count -= 1;
        if *count == 0 {
            self.resources.remove(&resource);
        }
        Ok(())
    }

    /// Pauses acquisition of new resources while existing owners are drained.
    /// Releases an exact batch of leases atomically after validating the full count.
    pub fn release_many(
        &mut self,
        resource: DrmDeviceResource,
        amount: usize,
    ) -> Result<(), DrmDeviceLifecycleError> {
        if amount == 0 {
            return Ok(());
        }
        let count = self
            .resources
            .get(&resource)
            .copied()
            .ok_or(DrmDeviceLifecycleError::ResourceNotOwned(resource))?;
        if count < amount {
            return Err(DrmDeviceLifecycleError::ResourceNotOwned(resource));
        }
        if count == amount {
            self.resources.remove(&resource);
        } else {
            self.resources.insert(resource, count - amount);
        }
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Open {
            return Err(DrmDeviceLifecycleError::NotOpen);
        }
        self.phase = DrmDevicePhase::Paused;
        Ok(())
    }

    /// Confirms that every dependent owner has released its resource
    /// lease after the device entered Paused. Pausing alone only blocks new
    /// acquisitions; it does not imply that existing resources are quiesced.
    pub fn validate_paused_resources_released(&self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Paused {
            return Err(DrmDeviceLifecycleError::NotPaused);
        }
        let outstanding = self
            .resources
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(resource, count)| (*resource, *count))
            .collect::<Vec<_>>();
        if outstanding.is_empty() {
            Ok(())
        } else {
            Err(DrmDeviceLifecycleError::ResourcesStillOwned(outstanding))
        }
    }

    /// Reopens resource acquisition after the session has resumed.
    pub fn resume(&mut self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Paused {
            return Err(DrmDeviceLifecycleError::NotPaused);
        }
        self.phase = DrmDevicePhase::Open;
        Ok(())
    }

    /// Begins teardown only after every dependent owner has released its lease.
    pub fn begin_close(&mut self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase == DrmDevicePhase::Closed {
            return Err(DrmDeviceLifecycleError::NotOpen);
        }
        let outstanding = self
            .resources
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(resource, count)| (*resource, *count))
            .collect::<Vec<_>>();
        if !outstanding.is_empty() {
            return Err(DrmDeviceLifecycleError::ResourcesStillOwned(outstanding));
        }
        self.phase = DrmDevicePhase::Removing;
        Ok(())
    }

    /// Completes teardown after the platform owner closes the session device.
    pub fn closed(&mut self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Removing {
            return Err(DrmDeviceLifecycleError::NotOpen);
        }
        self.phase = DrmDevicePhase::Closed;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/device_lifecycle_tests.rs"]
mod tests;
