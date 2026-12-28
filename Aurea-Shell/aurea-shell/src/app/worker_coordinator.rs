// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-side state machine for polling and waiting on compositor worker reports.

use std::sync::mpsc::{self, TryRecvError};

use super::worker_protocol::{
    RecoveryCommand, RecoveryTicket, ShellEndpoint, WorkerReport,
};

/// One update observed by the Shell coordinator.
#[derive(Debug, PartialEq, Eq)]
pub enum CoordinatorUpdate {
    Pending,
    TeardownBlocked {
        ticket: RecoveryTicket,
        diagnostic: String,
    },
    TeardownComplete,
    Failed {
        ticket: Option<RecoveryTicket>,
        diagnostic: String,
    },
    WorkerDisconnected,
}

/// Rejects duplicate, stale and unsolicited recovery commands.
pub struct WorkerCoordinator {
    endpoint: ShellEndpoint,
    blocked_ticket: Option<RecoveryTicket>,
    terminal: bool,
}

impl WorkerCoordinator {
    pub(super) fn new(endpoint: ShellEndpoint) -> Self {
        Self {
            endpoint,
            blocked_ticket: None,
            terminal: false,
        }
    }

    /// Polls without blocking the Shell thread.
    ///
    /// The caller can keep its narrow lifecycle loop responsive and must not
    /// join the worker unless this method reports TeardownComplete or Failed.
    pub fn poll(&mut self) -> CoordinatorUpdate {
        if self.terminal {
            return CoordinatorUpdate::Pending;
        }

        match self.endpoint.reports.try_recv() {
            Ok(WorkerReport::TeardownBlocked { ticket, diagnostic }) => {
                self.blocked_ticket = Some(ticket);
                CoordinatorUpdate::TeardownBlocked { ticket, diagnostic }
            }
            Ok(WorkerReport::TeardownComplete) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::TeardownComplete
            }
            Ok(WorkerReport::Failed { ticket, diagnostic }) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::Failed { ticket, diagnostic }
            }
            Err(TryRecvError::Empty) => CoordinatorUpdate::Pending,
            Err(TryRecvError::Disconnected) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::WorkerDisconnected
            }
        }
    }

    /// Waits for the next worker report without polling or spinning.
    ///
    /// Blocked reports are non-terminal: the caller must retain the worker
    /// handle and decide how to resolve the reported phase.
    pub fn wait_for_update(&mut self) -> CoordinatorUpdate {
        if self.terminal {
            return CoordinatorUpdate::Pending;
        }

        match self.endpoint.reports.recv() {
            Ok(WorkerReport::TeardownBlocked { ticket, diagnostic }) => {
                self.blocked_ticket = Some(ticket);
                CoordinatorUpdate::TeardownBlocked { ticket, diagnostic }
            }
            Ok(WorkerReport::TeardownComplete) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::TeardownComplete
            }
            Ok(WorkerReport::Failed { ticket, diagnostic }) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::Failed { ticket, diagnostic }
            }
            Err(_) => {
                self.blocked_ticket = None;
                self.terminal = true;
                CoordinatorUpdate::WorkerDisconnected
            }
        }
    }

    /// Sends a retry only for the exact currently blocked phase and generation.
    pub fn request_retry(&mut self, ticket: RecoveryTicket) -> Result<(), RetryRequestError> {
        if self.terminal {
            return Err(RetryRequestError::Terminal);
        }
        if self.blocked_ticket != Some(ticket) {
            return Err(RetryRequestError::StaleOrUnsolicited);
        }

        self.endpoint
            .commands
            .send(RecoveryCommand::Retry(ticket))
            .map_err(|_| RetryRequestError::WorkerDisconnected)?;

        // Clear the ticket only after the command has actually been delivered.
        self.blocked_ticket = None;
        Ok(())
    }

    /// Returns whether a terminal report has been observed.
    pub fn is_terminal(&self) -> bool {
        self.terminal
    }
}

/// Why the coordinator refused to send a retry command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryRequestError {
    Terminal,
    StaleOrUnsolicited,
    WorkerDisconnected,
}

impl From<mpsc::SendError<RecoveryCommand>> for RetryRequestError {
    fn from(_: mpsc::SendError<RecoveryCommand>) -> Self {
        Self::WorkerDisconnected
    }
}
