// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks GPU completion and legacy external ownership for reusable frame resources.

use std::{error::Error, fmt};

/// Lifecycle errors returned when a frame resource receives an invalid event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuFrameResourceError {
    AlreadyInUse,
    NotRendering,
    NotSubmitted,
    GpuWorkIncomplete,
    PresentationAlreadyResolved,
    KmsDoesNotOwnResource,
    KmsAlreadyOwnsResource,
    ExternalOwnershipNotReleased,
    ExternalOwnershipAlreadyReleased,
    ExternalAcquireNotSubmitted,
    ExternalAcquireAlreadySubmitted,
}

impl fmt::Display for GpuFrameResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::AlreadyInUse => "Frame resource is not available for rendering",
            Self::NotRendering => "Frame resource is not currently being rendered",
            Self::NotSubmitted => "Frame resource has no pending GPU submission",
            Self::GpuWorkIncomplete => {
                "GPU work must complete before KMS can take ownership of the frame"
            }
            Self::PresentationAlreadyResolved => {
                "Frame resource presentation has already been resolved"
            }
            Self::KmsDoesNotOwnResource => "KMS does not currently own this frame resource",
            Self::KmsAlreadyOwnsResource => "KMS already owns this frame resource",
            Self::ExternalOwnershipNotReleased => {
                "The frame resource has not been released to the external device ownership"
            }
            Self::ExternalOwnershipAlreadyReleased => {
                "The frame resource is not currently owned by the external device ownership"
            }
            Self::ExternalAcquireNotSubmitted => {
                "The external ownership acquire barrier has not been submitted"
            }
            Self::ExternalAcquireAlreadySubmitted => {
                "The external ownership acquire barrier is already pending"
            }
        };
        formatter.write_str(message)
    }
}

impl Error for GpuFrameResourceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameResourceState {
    Available,
    Rendering,
    Submitted {
        gpu_complete: bool,
        presentation_resolved: bool,
        kms_owned: bool,
        externally_owned: bool,
        external_acquire_pending: bool,
    },
}

/// Tracks when a GPU-produced image can safely be reused.
///
/// GPU completion, KMS release, and completion of the legacy external-ownership acquire
/// are independent conditions. A resource becomes available only after every
/// owner has released it and all GPU work has completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuFrameResource {
    state: FrameResourceState,
}

impl Default for GpuFrameResource {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuFrameResource {
    /// Creates a resource that is immediately available for rendering.
    pub const fn new() -> Self {
        Self {
            state: FrameResourceState::Available,
        }
    }

    /// Returns whether the resource may begin a new rendering operation.
    pub const fn is_available(&self) -> bool {
        matches!(self.state, FrameResourceState::Available)
    }

    /// Returns whether a GPU submission has been recorded for this resource.
    pub const fn is_submitted(&self) -> bool {
        matches!(self.state, FrameResourceState::Submitted { .. })
    }

    /// Returns whether the resource is submitted and has not been presented or
    /// transferred to KMS yet.
    pub const fn can_present(&self) -> bool {
        matches!(
            self.state,
            FrameResourceState::Submitted {
                presentation_resolved: false,
                kms_owned: false,
                ..
            }
        )
    }

    /// Returns whether the last GPU submission has completed.
    pub const fn is_gpu_complete(&self) -> bool {
        matches!(
            self.state,
            FrameResourceState::Available
                | FrameResourceState::Submitted {
                    gpu_complete: true,
                    ..
                }
        )
    }

    /// Whether a completed presentation can now reacquire external ownership.
    pub const fn can_acquire_from_foreign(&self) -> bool {
        matches!(
            self.state,
            FrameResourceState::Submitted {
                presentation_resolved: true,
                kms_owned: false,
                externally_owned: true,
                external_acquire_pending: false,
                ..
            }
        )
    }

    /// Returns whether ownership has been released to the external device ownership.
    pub const fn is_externally_owned(&self) -> bool {
        matches!(
            self.state,
            FrameResourceState::Submitted {
                externally_owned: true,
                ..
            }
        )
    }

    /// Begins recording/rendering into this resource.
    pub fn begin_render(&mut self) -> Result<(), GpuFrameResourceError> {
        if !self.is_available() {
            return Err(GpuFrameResourceError::AlreadyInUse);
        }
        self.state = FrameResourceState::Rendering;
        Ok(())
    }

    /// Cancels rendering only when the GPU queue rejected the submission.
    pub fn cancel_render(&mut self) -> Result<(), GpuFrameResourceError> {
        if self.state != FrameResourceState::Rendering {
            return Err(GpuFrameResourceError::NotRendering);
        }
        self.state = FrameResourceState::Available;
        Ok(())
    }

    /// Records an accepted or uncertain submission so the resource cannot be reused.
    pub fn mark_submitted(&mut self) -> Result<(), GpuFrameResourceError> {
        if self.state != FrameResourceState::Rendering {
            return Err(GpuFrameResourceError::NotRendering);
        }
        self.state = FrameResourceState::Submitted {
            gpu_complete: false,
            presentation_resolved: false,
            kms_owned: false,
            externally_owned: false,
            external_acquire_pending: false,
        };
        Ok(())
    }

    /// Records completion of the GPU submission associated with this resource.
    pub fn mark_gpu_complete(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
            ..
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        self.update_submitted(
            true,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        );
        Ok(())
    }

    /// Records KMS ownership when no explicit IN_FENCE_FD was attached.
    /// The GPU must have completed before this conservative hand-off.
    pub fn mark_kms_committed(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if !gpu_complete {
            return Err(GpuFrameResourceError::GpuWorkIncomplete);
        }
        self.validate_kms_commit(presentation_resolved, kms_owned, externally_owned)?;
        self.update_submitted(
            gpu_complete,
            true,
            true,
            externally_owned,
            external_acquire_pending,
        );
        Ok(())
    }

    /// Records KMS ownership after an accepted atomic commit with IN_FENCE_FD.
    pub fn mark_kms_committed_with_sync_fd(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        self.validate_kms_commit(presentation_resolved, kms_owned, externally_owned)?;
        self.update_submitted(
            gpu_complete,
            true,
            true,
            externally_owned,
            external_acquire_pending,
        );
        Ok(())
    }

    fn validate_kms_commit(
        &self,
        presentation_resolved: bool,
        kms_owned: bool,
        externally_owned: bool,
    ) -> Result<(), GpuFrameResourceError> {
        if presentation_resolved {
            return Err(GpuFrameResourceError::PresentationAlreadyResolved);
        }
        if kms_owned {
            return Err(GpuFrameResourceError::KmsAlreadyOwnsResource);
        }
        if !externally_owned {
            return Err(GpuFrameResourceError::ExternalOwnershipNotReleased);
        }
        Ok(())
    }

    /// Records that KMS has released a previously committed resource.
    pub fn mark_kms_released(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if !kms_owned {
            return Err(GpuFrameResourceError::KmsDoesNotOwnResource);
        }
        self.update_submitted(
            gpu_complete,
            presentation_resolved,
            false,
            externally_owned,
            external_acquire_pending,
        );
        Ok(())
    }

    /// Resolves a frame that will not be presented by KMS.
    pub fn mark_presentation_skipped(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if kms_owned {
            return Err(GpuFrameResourceError::KmsAlreadyOwnsResource);
        }
        if presentation_resolved {
            return Err(GpuFrameResourceError::PresentationAlreadyResolved);
        }
        self.update_submitted(
            gpu_complete,
            true,
            false,
            externally_owned,
            external_acquire_pending,
        );
        Ok(())
    }

    /// Records submission of the GPU release barrier to external ownership.
    pub fn mark_external_release_submitted(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if externally_owned {
            return Err(GpuFrameResourceError::ExternalOwnershipAlreadyReleased);
        }
        self.update_submitted(
            gpu_complete,
            presentation_resolved,
            kms_owned,
            true,
            external_acquire_pending,
        );
        Ok(())
    }

    /// Records submission of the legacy external-ownership acquire transition after KMS has released
    /// the framebuffer. This does not yet make the resource reusable.
    pub fn mark_external_acquire_submitted(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if !externally_owned {
            return Err(GpuFrameResourceError::ExternalOwnershipNotReleased);
        }
        if !presentation_resolved || kms_owned {
            return Err(GpuFrameResourceError::KmsAlreadyOwnsResource);
        }
        if external_acquire_pending {
            return Err(GpuFrameResourceError::ExternalAcquireAlreadySubmitted);
        }
        self.update_submitted(
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            true,
        );
        Ok(())
    }

    /// Records completion of the acquire submission. Call only after its
    /// GPU completion fence has signalled.
    pub fn mark_external_acquired(&mut self) -> Result<(), GpuFrameResourceError> {
        let FrameResourceState::Submitted {
            gpu_complete,
            presentation_resolved,
            kms_owned,
            externally_owned,
            external_acquire_pending,
        } = self.state
        else {
            return Err(GpuFrameResourceError::NotSubmitted);
        };
        if kms_owned {
            return Err(GpuFrameResourceError::KmsAlreadyOwnsResource);
        }
        if !externally_owned {
            return Err(GpuFrameResourceError::ExternalOwnershipNotReleased);
        }
        if !external_acquire_pending {
            return Err(GpuFrameResourceError::ExternalAcquireNotSubmitted);
        }
        self.update_submitted(gpu_complete, presentation_resolved, kms_owned, false, false);
        Ok(())
    }

    fn update_submitted(
        &mut self,
        gpu_complete: bool,
        presentation_resolved: bool,
        kms_owned: bool,
        externally_owned: bool,
        external_acquire_pending: bool,
    ) {
        self.state = if gpu_complete
            && presentation_resolved
            && !kms_owned
            && !externally_owned
            && !external_acquire_pending
        {
            FrameResourceState::Available
        } else {
            FrameResourceState::Submitted {
                gpu_complete,
                presentation_resolved,
                kms_owned,
                externally_owned,
                external_acquire_pending,
            }
        };
    }
}


// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identifiers and ownership lookup for GPU frames awaiting KMS release.

use std::{collections::BTreeMap, error::Error, fmt};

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
            Self::ResourceBusy(id) => write!(
                formatter,
                "GPU frame resource {} is still owned",
                id.get()
            ),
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
