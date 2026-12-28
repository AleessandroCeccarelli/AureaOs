// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed, thread-safe messages for compositor teardown recovery.

use std::sync::{Arc, atomic::AtomicBool, mpsc};

/// The owner-thread phase that prevented compositor teardown from completing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeardownPhase {
    Runtime,
    Display,
    Session,
}

/// Identifies one observed blocked teardown state. Commands carrying an older
/// generation are stale and must not be applied to a later failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryTicket {
    pub phase: TeardownPhase,
    pub generation: u64,
}

/// Maximum diagnostic size retained across the worker/Shell boundary.
const MAX_DIAGNOSTIC_CHARS: usize = 512;

#[derive(Debug)]
pub(super) enum WorkerReport {
    TeardownBlocked {
        ticket: RecoveryTicket,
        diagnostic: String,
    },
    TeardownComplete,
    Failed {
        ticket: Option<RecoveryTicket>,
        diagnostic: String,
    },
}

impl WorkerReport {
    pub fn blocked(ticket: RecoveryTicket, diagnostic: impl AsRef<str>) -> Self {
        Self::TeardownBlocked {
            ticket,
            diagnostic: bounded_diagnostic(diagnostic.as_ref()),
        }
    }

    pub fn failed(
        ticket: Option<RecoveryTicket>,
        diagnostic: impl AsRef<str>,
    ) -> Self {
        Self::Failed {
            ticket,
            diagnostic: bounded_diagnostic(diagnostic.as_ref()),
        }
    }
}

fn bounded_diagnostic(value: &str) -> String {
    value.chars().take(MAX_DIAGNOSTIC_CHARS).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryCommand {
    Retry(RecoveryTicket),
}

/// The worker owns its receiver and report sender. The Shell owns the
/// complementary endpoints; no compositor resources cross this boundary.
pub(super) struct WorkerEndpoint {
    pub reports: mpsc::Sender<WorkerReport>,
    pub commands: mpsc::Receiver<RecoveryCommand>,
    pub completion_reported: Arc<AtomicBool>,
}

pub(super) struct ShellEndpoint {
    pub reports: mpsc::Receiver<WorkerReport>,
    pub commands: mpsc::Sender<RecoveryCommand>,
}

pub(super) fn channel() -> (WorkerEndpoint, ShellEndpoint) {
    let (report_sender, report_receiver) = mpsc::channel();
    let (command_sender, command_receiver) = mpsc::channel();
    let completion_reported = Arc::new(AtomicBool::new(false));

    (
        WorkerEndpoint {
            reports: report_sender,
            commands: command_receiver,
            completion_reported,
        },
        ShellEndpoint {
            reports: report_receiver,
            commands: command_sender,
        },
    )
}
