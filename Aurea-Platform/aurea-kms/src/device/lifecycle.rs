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
    pub fn pause(&mut self) -> Result<(), DrmDeviceLifecycleError> {
        if self.phase != DrmDevicePhase::Open {
            return Err(DrmDeviceLifecycleError::NotOpen);
        }
        self.phase = DrmDevicePhase::Paused;
        Ok(())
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
mod tests {
    use super::*;

    #[test]
    fn device_cannot_close_until_every_dependent_owner_is_released() {
        let mut lifecycle = DrmDeviceLifecycle::new();
        lifecycle.open().unwrap();
        lifecycle.acquire(DrmDeviceResource::EventNotifier).unwrap();
        lifecycle.acquire(DrmDeviceResource::Renderer).unwrap();
        lifecycle.acquire(DrmDeviceResource::Renderer).unwrap();

        assert_eq!(
            lifecycle.begin_close(),
            Err(DrmDeviceLifecycleError::ResourcesStillOwned(vec![
                (DrmDeviceResource::EventNotifier, 1),
                (DrmDeviceResource::Renderer, 2),
            ]))
        );

        lifecycle.release(DrmDeviceResource::Renderer).unwrap();
        lifecycle.release(DrmDeviceResource::Renderer).unwrap();
        lifecycle.release(DrmDeviceResource::EventNotifier).unwrap();
        lifecycle.begin_close().unwrap();
        lifecycle.closed().unwrap();
        assert_eq!(lifecycle.phase(), DrmDevicePhase::Closed);
    }

    #[test]
    fn pause_blocks_new_resource_acquisition_until_resume() {
        let mut lifecycle = DrmDeviceLifecycle::new();
        lifecycle.open().unwrap();
        lifecycle.pause().unwrap();
        assert_eq!(
            lifecycle.acquire(DrmDeviceResource::KmsSurface),
            Err(DrmDeviceLifecycleError::NotOpen)
        );
        lifecycle.resume().unwrap();
        lifecycle.acquire(DrmDeviceResource::KmsSurface).unwrap();
    }

    #[test]
    fn each_open_uses_a_new_generation() {
        let mut lifecycle = DrmDeviceLifecycle::new();
        assert_eq!(lifecycle.open(), Ok(1));
        lifecycle.begin_close().unwrap();
        lifecycle.closed().unwrap();
        assert_eq!(lifecycle.open(), Ok(2));
    }

    #[test]
    fn stale_release_cannot_underflow_resource_ownership() {
        let mut lifecycle = DrmDeviceLifecycle::new();
        lifecycle.open().unwrap();
        assert_eq!(
            lifecycle.release(DrmDeviceResource::Framebuffer),
            Err(DrmDeviceLifecycleError::ResourceNotOwned(
                DrmDeviceResource::Framebuffer
            ))
        );
        assert_eq!(lifecycle.resource_count(DrmDeviceResource::Framebuffer), 0);
    }
}
