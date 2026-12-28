// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Application lifecycle state.

use crate::error::ShellError;

/// Current lifecycle state of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    Created,
    Running,
    /// Shutdown was requested, but the compositor has not reported a
    /// terminal teardown outcome yet. Shell remains available only to
    /// coordinate that lifecycle and must not be treated as stopped.
    ShutdownPending,
    Stopped,
}

/// Tracks and validates lifecycle transitions.
pub struct ShellLifecycle {
    state: ShellState,
}

impl ShellLifecycle {
    /// Creates a lifecycle tracker in the initial state.
    pub fn new() -> Self {
        Self {
            state: ShellState::Created,
        }
    }

    /// Returns the current lifecycle state.
    pub fn state(&self) -> ShellState {
        self.state
    }

    /// Starts the shell if it has not already been started.
    pub fn start(&mut self) -> Result<(), ShellError> {
        match self.state {
            ShellState::Created => {
                self.state = ShellState::Running;
                Ok(())
            }
            _ => Err(ShellError::InvalidLifecycleTransition(
                "Shell can only start from the Created state",
            )),
        }
    }

    /// Enters the non-terminal shutdown phase.
    ///
    /// Repeated requests are idempotent so duplicate shutdown events cannot
    /// bypass the compositor's teardown report.
    pub fn begin_shutdown(&mut self) -> Result<(), ShellError> {
        match self.state {
            ShellState::Running => {
                self.state = ShellState::ShutdownPending;
                Ok(())
            }
            ShellState::ShutdownPending => Ok(()),
            _ => Err(ShellError::InvalidLifecycleTransition(
                "Shell shutdown can only begin from the Running state",
            )),
        }
    }

    /// Marks Shell stopped only after the owner has received terminal
    /// compositor teardown completion.
    pub fn complete_shutdown(&mut self) -> Result<(), ShellError> {
        match self.state {
            ShellState::ShutdownPending => {
                self.state = ShellState::Stopped;
                Ok(())
            }
            _ => Err(ShellError::InvalidLifecycleTransition(
                "Shell shutdown can only complete from the ShutdownPending state",
            )),
        }
    }

    /// Performs an immediate local stop.
    ///
    /// This remains for startup rollback paths that have not entered the
    /// normal compositor shutdown protocol. Runtime shutdown requests must
    /// use begin_shutdown and complete_shutdown instead.
    pub fn stop(&mut self) -> Result<(), ShellError> {
        match self.state {
            ShellState::Running => {
                self.state = ShellState::Stopped;
                Ok(())
            }
            _ => Err(ShellError::InvalidLifecycleTransition(
                "Shell can only stop immediately from the Running state",
            )),
        }
    }
}

impl Default for ShellLifecycle {
    fn default() -> Self {
        Self::new()
    }
}
