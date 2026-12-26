// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-owned metadata and size hints for one xdg_toplevel.

/// One optional window-size dimension expressed in surface-geometry units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SizeHint {
    pub(super) width: Option<u32>,
    pub(super) height: Option<u32>,
}

impl SizeHint {
    fn from_protocol(width: i32, height: i32) -> Option<Self> {
        if width < 0 || height < 0 {
            return None;
        }
        Some(Self {
            width: (width > 0).then_some(width as u32),
            height: (height > 0).then_some(height as u32),
        })
    }
}

/// Minimum and maximum dimensions requested by the client.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SizeConstraints {
    pub(super) minimum: SizeHint,
    pub(super) maximum: SizeHint,
}

impl SizeConstraints {
    fn is_valid(self) -> bool {
        dimension_is_valid(self.minimum.width, self.maximum.width)
            && dimension_is_valid(self.minimum.height, self.maximum.height)
    }
}

fn dimension_is_valid(minimum: Option<u32>, maximum: Option<u32>) -> bool {
    match (minimum, maximum) {
        (Some(minimum), Some(maximum)) => minimum <= maximum,
        _ => true,
    }
}

/// Invalid client-supplied size constraints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SizeConstraintError {
    NegativeDimension,
    MinimumExceedsMaximum,
}

/// State belonging to one xdg_toplevel protocol object.
///
/// Title and app_id are immediate metadata. Size hints are double-buffered:
/// requests update the pending snapshot, which becomes current only when the
/// owning wl_surface commit path explicitly applies it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct XdgToplevelState {
    title: Option<String>,
    app_id: Option<String>,
    current_constraints: SizeConstraints,
    pending_constraints: SizeConstraints,
}

impl XdgToplevelState {
    pub(super) fn set_title(&mut self, title: String) {
        self.title = Some(title);
    }

    pub(super) fn set_app_id(&mut self, app_id: String) {
        self.app_id = Some(app_id);
    }

    pub(super) fn set_minimum(
        &mut self,
        width: i32,
        height: i32,
    ) -> Result<(), SizeConstraintError> {
        let minimum = SizeHint::from_protocol(width, height)
            .ok_or(SizeConstraintError::NegativeDimension)?;
        let candidate = SizeConstraints {
            minimum,
            ..self.pending_constraints
        };
        if !candidate.is_valid() {
            return Err(SizeConstraintError::MinimumExceedsMaximum);
        }
        self.pending_constraints = candidate;
        Ok(())
    }

    pub(super) fn set_maximum(
        &mut self,
        width: i32,
        height: i32,
    ) -> Result<(), SizeConstraintError> {
        let maximum = SizeHint::from_protocol(width, height)
            .ok_or(SizeConstraintError::NegativeDimension)?;
        let candidate = SizeConstraints {
            maximum,
            ..self.pending_constraints
        };
        if !candidate.is_valid() {
            return Err(SizeConstraintError::MinimumExceedsMaximum);
        }
        self.pending_constraints = candidate;
        Ok(())
    }

    /// Applies staged size hints at the owning surface's commit boundary.
    pub(super) fn apply_pending_constraints(&mut self) {
        self.current_constraints = self.pending_constraints;
    }

    /// XDG unmapping discards all role attributes and restores initial state.
    pub(super) fn reset_after_unmap(&mut self) {
        *self = Self::default();
    }

    pub(super) fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub(super) fn app_id(&self) -> Option<&str> {
        self.app_id.as_deref()
    }

    pub(super) fn current_constraints(&self) -> SizeConstraints {
        self.current_constraints
    }

    pub(super) fn pending_constraints(&self) -> SizeConstraints {
        self.pending_constraints
    }
}

/// Advances xdg_toplevel's double-buffered hints at the surface commit edge.
#[derive(Debug)]
pub(super) struct XdgToplevelCommitHook {
    state: std::sync::Arc<std::sync::Mutex<XdgToplevelState>>,
    lifecycle: std::sync::Arc<std::sync::Mutex<XdgSurfaceLifecycle>>,
}

impl XdgToplevelCommitHook {
    pub(super) fn new(
        state: std::sync::Arc<std::sync::Mutex<XdgToplevelState>>,
        lifecycle: std::sync::Arc<std::sync::Mutex<XdgSurfaceLifecycle>>,
    ) -> Self {
        Self { state, lifecycle }
    }
}

impl crate::core::SurfaceCommitHook for XdgToplevelCommitHook {
    fn on_commit(&self, buffer: crate::core::SurfaceBufferCommit) {
        let mut lifecycle = self.lifecycle.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let was_mapped = lifecycle.phase() == XdgSurfacePhase::Mapped;
        if was_mapped && buffer == crate::core::SurfaceBufferCommit::Detached {
            if lifecycle.commit_null_buffer().is_ok() {
                self.state.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .reset_after_unmap();
            }
            return;
        }

        self.state.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .apply_pending_constraints();

        match (lifecycle.phase(), buffer) {
            (XdgSurfacePhase::AwaitingInitialCommit, crate::core::SurfaceBufferCommit::Detached)
            | (XdgSurfacePhase::AwaitingInitialCommit, crate::core::SurfaceBufferCommit::Unchanged)
            | (XdgSurfacePhase::UnmappedAwaitingInitialCommit, crate::core::SurfaceBufferCommit::Detached)
            | (XdgSurfacePhase::UnmappedAwaitingInitialCommit, crate::core::SurfaceBufferCommit::Unchanged) => {
                let _ = lifecycle.commit_initial_without_buffer();
            }
            (XdgSurfacePhase::AwaitingInitialBufferCommit, crate::core::SurfaceBufferCommit::Attached)
            | (XdgSurfacePhase::Mapped, crate::core::SurfaceBufferCommit::Attached)
            | (XdgSurfacePhase::Mapped, crate::core::SurfaceBufferCommit::Unchanged) => {
                let _ = lifecycle.commit_buffer();
            }
            _ => {}
        }
    }
}
