// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Initial map/unmap and destruction state for one xdg_surface.

use super::role::XdgSurfaceRole;

/// Lifecycle phases relevant to XDG role construction and mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) enum XdgSurfacePhase {
    AwaitingRole,
    AwaitingInitialCommit,
    AwaitingInitialConfigureAck,
    AwaitingInitialBufferCommit,
    Mapped,
    UnmappedAwaitingInitialCommit,
    RoleDestroyed,
    Destroyed,
}

/// Invalid transition in the XDG surface lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) enum XdgSurfaceLifecycleError {
    RoleAlreadyAssigned,
    RoleNotAssigned,
    InitialCommitOutOfOrder,
    ConfigureNotAcknowledged,
    SurfaceNotMapped,
    RoleObjectStillAlive,
    AlreadyDestroyed,
}

/// Protocol lifecycle state. Configure serial ordering is owned separately by
/// ConfigureQueue; this state machine only tracks the initial mapping cycle
/// and role/resource lifetime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct XdgSurfaceLifecycle {
    phase: XdgSurfacePhase,
    role: Option<XdgSurfaceRole>,
}

impl Default for XdgSurfaceLifecycle {
    fn default() -> Self {
        Self {
            phase: XdgSurfacePhase::AwaitingRole,
            role: None,
        }
    }
}

impl XdgSurfaceLifecycle {
    pub(in crate::xdg_shell) fn phase(&self) -> XdgSurfacePhase {
        self.phase
    }

    pub(in crate::xdg_shell) fn role(&self) -> Option<XdgSurfaceRole> {
        self.role
    }

    pub(in crate::xdg_shell) fn assign_role(
        &mut self,
        role: XdgSurfaceRole,
    ) -> Result<(), XdgSurfaceLifecycleError> {
        if self.phase != XdgSurfacePhase::AwaitingRole {
            return Err(XdgSurfaceLifecycleError::RoleAlreadyAssigned);
        }
        self.role = Some(role);
        self.phase = XdgSurfacePhase::AwaitingInitialCommit;
        Ok(())
    }

    /// Records the required initial commit with no attached buffer.
    pub(in crate::xdg_shell) fn commit_initial_without_buffer(
        &mut self,
    ) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::AwaitingInitialCommit
            | XdgSurfacePhase::UnmappedAwaitingInitialCommit => {
                self.phase = XdgSurfacePhase::AwaitingInitialConfigureAck;
                Ok(())
            }
            XdgSurfacePhase::Destroyed | XdgSurfacePhase::RoleDestroyed => {
                Err(XdgSurfaceLifecycleError::AlreadyDestroyed)
            }
            _ => Err(XdgSurfaceLifecycleError::InitialCommitOutOfOrder),
        }
    }

    /// Records a valid acknowledgement of an outstanding initial configure.
    ///
    /// Repeated acknowledgements of newer configure events before the first
    /// buffer commit remain valid; serial validity is checked by ConfigureQueue.
    pub(in crate::xdg_shell) fn acknowledge_initial_configure(
        &mut self,
    ) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::AwaitingInitialConfigureAck => {
                self.phase = XdgSurfacePhase::AwaitingInitialBufferCommit;
                Ok(())
            }
            XdgSurfacePhase::AwaitingInitialBufferCommit | XdgSurfacePhase::Mapped => Ok(()),
            XdgSurfacePhase::Destroyed | XdgSurfacePhase::RoleDestroyed => {
                Err(XdgSurfaceLifecycleError::AlreadyDestroyed)
            }
            _ => Err(XdgSurfaceLifecycleError::ConfigureNotAcknowledged),
        }
    }

    /// Records the first valid non-null buffer commit after configure ack.
    pub(in crate::xdg_shell) fn commit_buffer(&mut self) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::AwaitingInitialBufferCommit | XdgSurfacePhase::Mapped => {
                self.phase = XdgSurfacePhase::Mapped;
                Ok(())
            }
            XdgSurfacePhase::Destroyed | XdgSurfacePhase::RoleDestroyed => {
                Err(XdgSurfaceLifecycleError::AlreadyDestroyed)
            }
            _ => Err(XdgSurfaceLifecycleError::ConfigureNotAcknowledged),
        }
    }

    /// Records a null-buffer commit that unmaps an already mapped role surface.
    pub(in crate::xdg_shell) fn commit_null_buffer(&mut self) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::Mapped => {
                self.phase = XdgSurfacePhase::UnmappedAwaitingInitialCommit;
                Ok(())
            }
            XdgSurfacePhase::Destroyed | XdgSurfacePhase::RoleDestroyed => {
                Err(XdgSurfaceLifecycleError::AlreadyDestroyed)
            }
            _ => Err(XdgSurfaceLifecycleError::SurfaceNotMapped),
        }
    }

    /// Records destruction of the role-specific object.
    pub(in crate::xdg_shell) fn destroy_role(&mut self) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::AwaitingRole => {
                Err(XdgSurfaceLifecycleError::RoleNotAssigned)
            }
            XdgSurfacePhase::RoleDestroyed | XdgSurfacePhase::Destroyed => {
                Err(XdgSurfaceLifecycleError::AlreadyDestroyed)
            }
            _ => {
                self.phase = XdgSurfacePhase::RoleDestroyed;
                Ok(())
            }
        }
    }

    /// Destroys the xdg_surface only after its role object is gone.
    pub(in crate::xdg_shell) fn destroy_surface(&mut self) -> Result<(), XdgSurfaceLifecycleError> {
        match self.phase {
            XdgSurfacePhase::AwaitingRole | XdgSurfacePhase::RoleDestroyed => {
                self.phase = XdgSurfacePhase::Destroyed;
                Ok(())
            }
            XdgSurfacePhase::Destroyed => Err(XdgSurfaceLifecycleError::AlreadyDestroyed),
            _ => Err(XdgSurfaceLifecycleError::RoleObjectStillAlive),
        }
    }
}
