// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identifiers and ownership lookup for GPU frames awaiting KMS release.

use std::{collections::BTreeMap, error::Error, fmt};

use super::gpu_frame_resource::{GpuFrameResource, GpuFrameResourceError};

// Resource state and registry share this renderer-neutral module.

/// Stable identifier assigned to one registered render-target image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GpuFrameResourceId(u64);

impl GpuFrameResourceId {
    /// Numeric identifier suitable for diagnostics and external registries.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Errors returned by the frame-resource registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuFrameResourceRegistryError {
    IdentifierExhausted,
    UnknownResource(GpuFrameResourceId),
    ResourceBusy(GpuFrameResourceId),
    Lifecycle(GpuFrameResourceError),
}

impl fmt::Display for GpuFrameResourceRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentifierExhausted => {
                formatter.write_str("GPU frame-resource identifiers are exhausted")
            }
            Self::UnknownResource(id) => {
                write!(formatter, "Unknown GPU frame resource {}", id.get())
            }
            Self::ResourceBusy(id) => {
                write!(formatter, "GPU frame resource {} is still owned", id.get())
            }
            Self::Lifecycle(error) => {
                write!(formatter, "GPU frame-resource lifecycle failed: {error}")
            }
        }
    }
}

impl Error for GpuFrameResourceRegistryError {}

impl From<GpuFrameResourceError> for GpuFrameResourceRegistryError {
    fn from(error: GpuFrameResourceError) -> Self {
        Self::Lifecycle(error)
    }
}

/// Owns lifecycle records for render-target images registered with one output.
///
/// The registry deliberately stores lifecycle state only: GPU images and
/// GBM/DRM framebuffer objects remain owned by the output's resource pool.
/// An entry can be removed only after GPU, KMS and legacy external ownership
/// have all been resolved.
#[derive(Debug, Default)]
pub struct GpuFrameResourceRegistry {
    next_id: u64,
    resources: BTreeMap<GpuFrameResourceId, GpuFrameResource>,
}

impl GpuFrameResourceRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new resource and returns its stable identifier.
    pub fn register(&mut self) -> Result<GpuFrameResourceId, GpuFrameResourceRegistryError> {
        let id = GpuFrameResourceId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(GpuFrameResourceRegistryError::IdentifierExhausted)?;
        self.resources.insert(id, GpuFrameResource::new());
        Ok(id)
    }

    /// Returns the number of registered resources.
    pub fn len(&self) -> usize {
        self.resources.len()
    }

    /// Returns whether no resources are registered.
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    /// Returns whether a registered resource is ready for rendering.
    pub fn is_available(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.is_available())
    }

    /// Returns whether the resource has completed the render-to-submit transition.
    pub fn is_submitted(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.is_submitted())
    }

    /// Returns whether a submitted resource can be handed to KMS.
    pub fn can_present(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.can_present())
    }

    /// Returns whether the resource's GPU submission has completed.
    pub fn is_gpu_complete(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.is_gpu_complete())
    }

    /// Whether a released resource is ready for its legacy external-ownership acquire.
    pub fn can_acquire_from_foreign(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.can_acquire_from_foreign())
    }

    /// Returns whether the resource has been released to the external device ownership.
    pub fn is_externally_owned(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<bool, GpuFrameResourceRegistryError> {
        Ok(self.resource(id)?.is_externally_owned())
    }

    /// Begins rendering into a registered resource.
    pub fn begin_render(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.begin_render()?;
        Ok(())
    }

    /// Cancels a render whose GPU queue submission was rejected.
    pub fn cancel_render(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.cancel_render()?;
        Ok(())
    }

    /// Records successful GPU queue submission.
    pub fn mark_submitted(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_submitted()?;
        Ok(())
    }

    /// Records completion of the GPU submission.
    pub fn mark_gpu_complete(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_gpu_complete()?;
        Ok(())
    }

    /// Records KMS ownership after a conservative GPU-complete hand-off.
    pub fn mark_kms_committed(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_kms_committed()?;
        Ok(())
    }

    /// Records KMS ownership after a sync-file-fenced atomic commit.
    pub fn mark_kms_committed_with_sync_fd(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_kms_committed_with_sync_fd()?;
        Ok(())
    }

    /// Records the page-flip release of a previously scanned-out resource.
    pub fn mark_kms_released(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_kms_released()?;
        Ok(())
    }

    /// Resolves a submitted frame that will not be presented.
    pub fn mark_presentation_skipped(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_presentation_skipped()?;
        Ok(())
    }

    /// Records that a legacy external-ownership release transition was submitted.
    pub fn mark_external_release_submitted(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_external_release_submitted()?;
        Ok(())
    }

    /// Records submission of the acquire barrier after KMS released the image.
    pub fn mark_external_acquire_submitted(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_external_acquire_submitted()?;
        Ok(())
    }

    /// Records completion of the legacy external-ownership acquire transition.
    pub fn mark_external_acquired(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        self.resource_mut(id)?.mark_external_acquired()?;
        Ok(())
    }

    /// Removes an entry only when every owner has released the resource.
    pub fn unregister(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<(), GpuFrameResourceRegistryError> {
        if !self.resource(id)?.is_available() {
            return Err(GpuFrameResourceRegistryError::ResourceBusy(id));
        }
        self.resources.remove(&id);
        Ok(())
    }

    fn resource(
        &self,
        id: GpuFrameResourceId,
    ) -> Result<&GpuFrameResource, GpuFrameResourceRegistryError> {
        self.resources
            .get(&id)
            .ok_or(GpuFrameResourceRegistryError::UnknownResource(id))
    }

    fn resource_mut(
        &mut self,
        id: GpuFrameResourceId,
    ) -> Result<&mut GpuFrameResource, GpuFrameResourceRegistryError> {
        self.resources
            .get_mut(&id)
            .ok_or(GpuFrameResourceRegistryError::UnknownResource(id))
    }
}
