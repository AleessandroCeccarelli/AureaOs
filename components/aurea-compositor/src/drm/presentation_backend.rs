// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Executes the KMS side of a GPU framebuffer presentation.
//!
//! The adapter owns one output's frame-lifecycle coordinator while leaving
//! framebuffer object storage and render scheduling to their respective
//! owners. The caller supplies primary-plane state and keeps candidate and
//! current framebuffer objects alive until KMS and GPU ownership are resolved.

use std::{error::Error, fmt};

use smithay::{
    backend::drm::{DrmNode, DrmSurface, PlaneState},
    reexports::drm::control::crtc,
};

use super::{
    frame_coordinator::{DrmOutputFrameCoordinator, DrmOutputFrameError},
    presentation::DrmFramebufferId,
};

/// Errors returned while submitting or completing a KMS presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmPresentationBackendError {
    /// Atomic TEST_ONLY is required; legacy KMS cannot provide that guarantee.
    LegacySurfaceUnsupported,
    /// Every active GPU plane must provide a sync-file IN_FENCE_FD.
    MissingActivePlane,
    /// Every active GPU plane must provide a sync-file IN_FENCE_FD.
    MissingInFence,
    /// The event belongs to a different DRM device or CRTC.
    UnexpectedCrtc,
    /// Smithay rejected the KMS operation.
    KmsOperation(String),
    /// The lifecycle tracker rejected an invalid transition.
    Lifecycle(DrmOutputFrameError),
    /// A failed KMS operation could not roll back its lifecycle transaction.
    Recovery {
        operation: String,
        lifecycle: DrmOutputFrameError,
    },
}

impl fmt::Display for DrmPresentationBackendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LegacySurfaceUnsupported => {
                formatter.write_str("GPU presentation requires atomic DRM TEST_ONLY support")
            }
            Self::MissingActivePlane => {
                formatter.write_str("GPU presentation requires at least one configured DRM plane")
            }
            Self::MissingInFence => formatter
                .write_str("GPU KMS presentation requires a sync-file fence on every active plane"),
            Self::UnexpectedCrtc => {
                formatter.write_str("DRM vblank event does not belong to this presentation surface")
            }
            Self::KmsOperation(message) => write!(formatter, "KMS presentation failed: {message}"),
            Self::Lifecycle(error) => {
                write!(formatter, "Invalid KMS presentation lifecycle: {error}")
            }
            Self::Recovery {
                operation,
                lifecycle,
            } => write!(
                formatter,
                "{operation}; DRM presentation lifecycle recovery failed: {lifecycle}"
            ),
        }
    }
}

impl Error for DrmPresentationBackendError {}

impl From<DrmOutputFrameError> for DrmPresentationBackendError {
    fn from(error: DrmOutputFrameError) -> Self {
        Self::Lifecycle(error)
    }
}

/// Owns the per-CRTC presentation state for one Smithay DRM surface.
#[derive(Debug)]
pub struct DrmPresentationBackend {
    node: DrmNode,
    crtc: crtc::Handle,
    frames: DrmOutputFrameCoordinator,
    pending_mode_rollback: Option<smithay::reexports::drm::control::Mode>,
}

impl DrmPresentationBackend {
    /// Creates a presentation adapter for the exact DRM node and CRTC.
    pub fn new(node: DrmNode, surface: &DrmSurface) -> Self {
        Self {
            node,
            crtc: surface.crtc(),
            frames: DrmOutputFrameCoordinator::new(),
            pending_mode_rollback: None,
        }
    }

    /// Arms restoration of the active mode if the next modeset presentation fails.
    pub fn arm_mode_rollback(&mut self, previous: smithay::reexports::drm::control::Mode) {
        self.pending_mode_rollback = Some(previous);
    }

    /// Cancels an armed mode rollback after the caller abandons the staged mode.
    pub fn cancel_mode_rollback(&mut self) {
        self.pending_mode_rollback = None;
    }

    fn rollback_mode_change(&mut self, surface: &DrmSurface) -> Result<(), String> {
        if let Some(previous) = self.pending_mode_rollback.take() {
            surface.use_mode(previous).map_err(|error| {
                self.pending_mode_rollback = Some(previous);
                error.to_string()
            })?;
        }
        Ok(())
    }

    /// Returns the DRM device associated with this presentation surface.
    pub fn node(&self) -> DrmNode {
        self.node
    }

    /// Returns the CRTC associated with this presentation surface.
    pub fn crtc(&self) -> crtc::Handle {
        self.crtc
    }

    /// Returns the framebuffer currently known to be scanned out.
    pub fn current(&self) -> Option<DrmFramebufferId> {
        self.frames.current()
    }

    /// Returns the candidate awaiting its KMS completion event.
    pub fn pending(&self) -> Option<DrmFramebufferId> {
        self.frames.pending()
    }

    /// Registers a framebuffer before it can be submitted to this output.
    ///
    /// The caller must also drive the returned resource through rendering and
    /// GPU submission using frame_coordinator_mut before KMS presentation.
    pub fn register_framebuffer(
        &mut self,
        framebuffer: DrmFramebufferId,
    ) -> Result<
        crate::drm::gpu_frame_resource_registry::GpuFrameResourceId,
        DrmPresentationBackendError,
    > {
        self.frames
            .register_framebuffer(framebuffer)
            .map_err(Into::into)
    }

    /// Accesses the per-output frame lifecycle for GPU completion and resource ownership.
    pub fn frame_coordinator_mut(&mut self) -> &mut DrmOutputFrameCoordinator {
        &mut self.frames
    }

    /// Validates the synchronization contract for a set of active DRM planes.
    ///
    /// Each boolean indicates whether the corresponding active plane has an
    /// IN_FENCE_FD. An empty set is never a valid presentation.
    pub fn validate_plane_synchronization(
        active_plane_fences: &[bool],
        require_in_fence: bool,
    ) -> Result<(), DrmPresentationBackendError> {
        if active_plane_fences.is_empty() {
            return Err(DrmPresentationBackendError::MissingActivePlane);
        }
        if require_in_fence && active_plane_fences.iter().any(|has_fence| !has_fence) {
            return Err(DrmPresentationBackendError::MissingInFence);
        }
        Ok(())
    }

    /// Tests and submits one primary-plane state using explicit IN_FENCE_FD synchronization.
    ///
    /// Every active plane must provide a sync-file fence. This is the preferred
    /// path when GPU work is submitted asynchronously.
    pub fn submit(
        &mut self,
        surface: &DrmSurface,
        candidate: DrmFramebufferId,
        planes: &[PlaneState<'_>],
    ) -> Result<(), DrmPresentationBackendError> {
        self.submit_with_sync_policy(surface, candidate, planes, true)
    }

    /// Tests and submits a frame after the caller has synchronously waited for
    /// all GPU work that writes its framebuffer to complete.
    ///
    /// This path intentionally permits planes without IN_FENCE_FD because the
    /// GPU-completion wait has already established that KMS can safely read
    /// the image. Do not use it with an in-flight GPU submission.
    pub fn submit_after_gpu_completion(
        &mut self,
        surface: &DrmSurface,
        candidate: DrmFramebufferId,
        planes: &[PlaneState<'_>],
    ) -> Result<(), DrmPresentationBackendError> {
        self.submit_with_sync_policy(surface, candidate, planes, false)
    }

    fn submit_with_sync_policy(
        &mut self,
        surface: &DrmSurface,
        candidate: DrmFramebufferId,
        planes: &[PlaneState<'_>],
        require_in_fence: bool,
    ) -> Result<(), DrmPresentationBackendError> {
        if surface.is_legacy() {
            let _ = self.rollback_mode_change(surface);
            return Err(DrmPresentationBackendError::LegacySurfaceUnsupported);
        }
        if surface.crtc() != self.crtc {
            let _ = self.rollback_mode_change(surface);
            return Err(DrmPresentationBackendError::UnexpectedCrtc);
        }

        let active_plane_fences = planes
            .iter()
            .filter_map(|plane| plane.config.as_ref())
            .map(|config| config.fence.is_some())
            .collect::<Vec<_>>();
        if let Err(error) =
            Self::validate_plane_synchronization(&active_plane_fences, require_in_fence)
        {
            let _ = self.rollback_mode_change(surface);
            return Err(error);
        }

        let requires_modeset = surface.commit_pending();
        if let Err(error) = self.frames.begin_presentation(candidate) {
            let rollback = self.rollback_mode_change(surface);
            return Err(DrmPresentationBackendError::KmsOperation(match rollback {
                Ok(()) => format!("Unable to begin frame presentation: {error}"),
                Err(restore) => format!(
                    "Unable to begin frame presentation: {error}; restoring previous KMS mode failed: {restore}"
                ),
            }));
        }

        if let Err(error) = surface.test_state(planes.iter().cloned(), requires_modeset) {
            let operation = format!("Atomic TEST_ONLY rejected the GPU framebuffer: {error}");
            let rollback = self.rollback_mode_change(surface);
            return match self.frames.presentation_test_failed() {
                Ok(_) => Err(DrmPresentationBackendError::KmsOperation(match rollback {
                    Ok(()) => operation,
                    Err(restore) => {
                        format!("{operation}; restoring previous KMS mode failed: {restore}")
                    }
                })),
                Err(lifecycle) => Err(DrmPresentationBackendError::Recovery {
                    operation,
                    lifecycle,
                }),
            };
        }

        if let Err(error) = self.frames.presentation_test_passed() {
            let rollback = self.rollback_mode_change(surface);
            return Err(DrmPresentationBackendError::KmsOperation(match rollback {
                Ok(()) => format!("Frame lifecycle rejected successful TEST_ONLY: {error}"),
                Err(restore) => format!(
                    "Frame lifecycle rejected successful TEST_ONLY: {error}; restoring previous KMS mode failed: {restore}"
                ),
            }));
        }
        if let Err(error) = self.frames.validate_commit_ready(require_in_fence) {
            let operation =
                format!("KMS commit preconditions failed after TEST_ONLY validation: {error}");
            let rollback = self.rollback_mode_change(surface);
            return match self.frames.presentation_commit_failed() {
                Ok(_) => Err(DrmPresentationBackendError::KmsOperation(match rollback {
                    Ok(()) => operation,
                    Err(restore) => {
                        format!("{operation}; restoring previous KMS mode failed: {restore}")
                    }
                })),
                Err(lifecycle) => Err(DrmPresentationBackendError::Recovery {
                    operation,
                    lifecycle,
                }),
            };
        }

        let submission = if requires_modeset {
            surface.commit(planes.iter().cloned(), true)
        } else {
            surface.page_flip(planes.iter().cloned(), true)
        };

        if let Err(error) = submission {
            let operation = format!("KMS rejected the GPU framebuffer commit: {error}");
            let rollback = self.rollback_mode_change(surface);
            return match self.frames.presentation_commit_failed() {
                Ok(_) => Err(DrmPresentationBackendError::KmsOperation(match rollback {
                    Ok(()) => operation,
                    Err(restore) => {
                        format!("{operation}; restoring previous KMS mode failed: {restore}")
                    }
                })),
                Err(lifecycle) => Err(DrmPresentationBackendError::Recovery {
                    operation,
                    lifecycle,
                }),
            };
        }

        self.frames.presentation_commit_accepted(require_in_fence)?;
        Ok(())
    }

    /// Completes the outstanding presentation when its DRM vblank arrives.
    ///
    /// Returns the previously scanned-out framebuffer. The caller may retire
    /// it only after its independent GPU-completion condition is met.
    pub fn on_vblank(
        &mut self,
        node: DrmNode,
        crtc: crtc::Handle,
    ) -> Result<Option<DrmFramebufferId>, DrmPresentationBackendError> {
        if node != self.node || crtc != self.crtc {
            return Err(DrmPresentationBackendError::UnexpectedCrtc);
        }

        let displayed = self
            .frames
            .pending()
            .ok_or(DrmPresentationBackendError::Lifecycle(
                DrmOutputFrameError::NoPendingFrame,
            ))?;

        let released = self
            .frames
            .page_flip_complete(displayed)
            .map_err(DrmPresentationBackendError::from)?;
        self.pending_mode_rollback = None;
        Ok(released)
    }
}
