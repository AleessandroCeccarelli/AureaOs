// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-owned metadata and size hints for one xdg_toplevel.

use super::super::lifecycle::{XdgSurfaceLifecycle, XdgSurfacePhase};

/// One optional window-size dimension expressed in surface-geometry units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct SizeHint {
    pub(in crate::xdg_shell) width: Option<u32>,
    pub(in crate::xdg_shell) height: Option<u32>,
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
pub(in crate::xdg_shell) struct SizeConstraints {
    pub(in crate::xdg_shell) minimum: SizeHint,
    pub(in crate::xdg_shell) maximum: SizeHint,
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
pub(in crate::xdg_shell) enum SizeConstraintError {
    NegativeDimension,
    MinimumExceedsMaximum,
}

/// State belonging to one xdg_toplevel protocol object.
///
/// Title and app_id are immediate metadata. Size hints are double-buffered:
/// requests update the pending snapshot, which becomes current only when the
/// owning wl_surface commit path explicitly applies it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct XdgToplevelState {
    title: Option<String>,
    app_id: Option<String>,
    current_constraints: SizeConstraints,
    pending_constraints: SizeConstraints,
}

impl XdgToplevelState {
    pub(in crate::xdg_shell) fn set_title(&mut self, title: String) {
        self.title = Some(title);
    }

    pub(in crate::xdg_shell) fn set_app_id(&mut self, app_id: String) {
        self.app_id = Some(app_id);
    }

    pub(in crate::xdg_shell) fn set_minimum(
        &mut self,
        width: i32,
        height: i32,
    ) -> Result<(), SizeConstraintError> {
        let minimum =
            SizeHint::from_protocol(width, height).ok_or(SizeConstraintError::NegativeDimension)?;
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

    pub(in crate::xdg_shell) fn set_maximum(
        &mut self,
        width: i32,
        height: i32,
    ) -> Result<(), SizeConstraintError> {
        let maximum =
            SizeHint::from_protocol(width, height).ok_or(SizeConstraintError::NegativeDimension)?;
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
    pub(in crate::xdg_shell) fn apply_pending_constraints(&mut self) {
        self.current_constraints = self.pending_constraints;
    }

    /// XDG unmapping discards all role attributes and restores initial state.
    pub(in crate::xdg_shell) fn reset_after_unmap(&mut self) {
        *self = Self::default();
    }

    pub(in crate::xdg_shell) fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub(in crate::xdg_shell) fn app_id(&self) -> Option<&str> {
        self.app_id.as_deref()
    }

    pub(in crate::xdg_shell) fn current_constraints(&self) -> SizeConstraints {
        self.current_constraints
    }

    pub(in crate::xdg_shell) fn pending_constraints(&self) -> SizeConstraints {
        self.pending_constraints
    }
}

/// Advances role state and emits configure sequences at the surface commit edge.
#[derive(Debug)]
pub(in crate::xdg_shell) struct XdgToplevelCommitHook {
    state: std::sync::Arc<std::sync::Mutex<XdgToplevelState>>,
    lifecycle: std::sync::Arc<std::sync::Mutex<XdgSurfaceLifecycle>>,
    configure: std::sync::Arc<std::sync::Mutex<super::super::configure::XdgConfigureManager>>,
    xdg_surface: wayland_protocols::xdg::shell::server::xdg_surface::XdgSurface,
    toplevel: wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel,
    window_geometry:
        std::sync::Arc<std::sync::Mutex<super::super::window_geometry::WindowGeometryManager>>,
    surface_id: crate::WaylandSurfaceId,
    events: crate::toplevel_events::ToplevelEventQueue,
}

impl XdgToplevelCommitHook {
    pub(in crate::xdg_shell) fn new(
        state: std::sync::Arc<std::sync::Mutex<XdgToplevelState>>,
        lifecycle: std::sync::Arc<std::sync::Mutex<XdgSurfaceLifecycle>>,
        configure: std::sync::Arc<std::sync::Mutex<super::super::configure::XdgConfigureManager>>,
        xdg_surface: wayland_protocols::xdg::shell::server::xdg_surface::XdgSurface,
        toplevel: wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel,
        window_geometry: std::sync::Arc<
            std::sync::Mutex<super::super::window_geometry::WindowGeometryManager>,
        >,
        surface_id: crate::WaylandSurfaceId,
        events: crate::toplevel_events::ToplevelEventQueue,
    ) -> Self {
        Self {
            state,
            lifecycle,
            configure,
            xdg_surface,
            toplevel,
            window_geometry,
            surface_id,
            events,
        }
    }

    fn send_initial_configure(&self, next_serial: &mut dyn FnMut() -> u32) {
        let serial = next_serial();
        let snapshot = super::super::configure::ToplevelConfigureState::default();

        let recorded = self
            .configure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .record(serial, snapshot.clone());

        if recorded.is_err() {
            return;
        }

        self.toplevel
            .configure(snapshot.width, snapshot.height, snapshot.states);
        self.xdg_surface.configure(serial);
    }
}

impl crate::core::SurfaceCommitHook for XdgToplevelCommitHook {
    fn on_commit(
        &self,
        buffer: crate::core::SurfaceBufferCommit,
        next_serial: &mut dyn FnMut() -> u32,
    ) {
        self.window_geometry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .apply_pending();

        let mut lifecycle = self
            .lifecycle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let was_mapped = lifecycle.phase() == XdgSurfacePhase::Mapped;
        if was_mapped && buffer == crate::core::SurfaceBufferCommit::Detached {
            if lifecycle.commit_null_buffer().is_ok() {
                self.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .reset_after_unmap();
                self.events
                    .push(crate::toplevel_events::XdgToplevelEvent::Unmapped {
                        surface: self.surface_id.clone(),
                    });
            }
            return;
        }

        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .apply_pending_constraints();

        let initial_commit = matches!(
            (lifecycle.phase(), buffer),
            (
                XdgSurfacePhase::AwaitingInitialCommit,
                crate::core::SurfaceBufferCommit::Detached
            ) | (
                XdgSurfacePhase::AwaitingInitialCommit,
                crate::core::SurfaceBufferCommit::Unchanged
            ) | (
                XdgSurfacePhase::UnmappedAwaitingInitialCommit,
                crate::core::SurfaceBufferCommit::Detached
            ) | (
                XdgSurfacePhase::UnmappedAwaitingInitialCommit,
                crate::core::SurfaceBufferCommit::Unchanged
            )
        );

        if initial_commit && lifecycle.commit_initial_without_buffer().is_ok() {
            drop(lifecycle);
            self.send_initial_configure(next_serial);
            return;
        }

        if matches!(
            (lifecycle.phase(), buffer),
            (
                XdgSurfacePhase::AwaitingInitialBufferCommit,
                crate::core::SurfaceBufferCommit::Attached
            ) | (
                XdgSurfacePhase::Mapped,
                crate::core::SurfaceBufferCommit::Attached
            ) | (
                XdgSurfacePhase::Mapped,
                crate::core::SurfaceBufferCommit::Unchanged
            )
        ) {
            let _ = lifecycle.commit_buffer();
            if !was_mapped && lifecycle.phase() == XdgSurfacePhase::Mapped {
                self.events
                    .push(crate::toplevel_events::XdgToplevelEvent::Mapped {
                        surface: self.surface_id.clone(),
                    });
            }
        }

        // The acknowledged snapshot remains owned by the configure manager
        // until this commit boundary; policy application is added with the
        // Windowing adapter, not in the protocol resource.
        let _ = self
            .configure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_for_commit();
    }
}
