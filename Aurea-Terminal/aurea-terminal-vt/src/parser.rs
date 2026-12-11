// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal VT Adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded adapter around the upstream VTE state-machine parser.

use vte::{Params, Parser, Perform};

use crate::VtAction;

/// Maximum number of PTY bytes accepted by one parser call.
pub const MAX_VT_BATCH_BYTES: usize = 64 * 1024;

/// Invalid input batch supplied to the VT parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtInputError {
    BatchTooLarge { actual: usize, maximum: usize },
}

impl std::fmt::Display for VtInputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BatchTooLarge { actual, maximum } => {
                write!(
                    formatter,
                    "VT input batch is {actual} bytes; maximum is {maximum}"
                )
            }
        }
    }
}

impl std::error::Error for VtInputError {}

/// Stateful VT parser. State persists across calls, including incomplete
/// UTF-8 code points and escape sequences split across PTY read boundaries.
#[derive(Default)]
pub struct VtParser {
    parser: Parser,
}

impl VtParser {
    /// Creates a fresh parser in the VT ground state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses one bounded byte batch into Aurea-owned actions.
    ///
    /// Callers should feed PTY chunks as they arrive. The parser retains
    /// protocol state between calls, so splitting a sequence across chunks
    /// does not reset or lose that state.
    pub fn advance(&mut self, bytes: &[u8]) -> Result<Vec<VtAction>, VtInputError> {
        if bytes.len() > MAX_VT_BATCH_BYTES {
            return Err(VtInputError::BatchTooLarge {
                actual: bytes.len(),
                maximum: MAX_VT_BATCH_BYTES,
            });
        }

        let mut performer = ActionCollector::default();
        self.parser.advance(&mut performer, bytes);
        Ok(performer.actions)
    }
}

#[derive(Default)]
struct ActionCollector {
    actions: Vec<VtAction>,
}

impl ActionCollector {
    fn collect_params(params: &Params) -> Vec<Vec<u16>> {
        params.iter().map(|group| group.to_vec()).collect()
    }
}

impl Perform for ActionCollector {
    fn print(&mut self, character: char) {
        self.actions.push(VtAction::Print(character));
    }

    fn execute(&mut self, byte: u8) {
        self.actions.push(VtAction::Execute(byte));
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        self.actions.push(VtAction::Csi {
            params: Self::collect_params(params),
            intermediates: intermediates.to_vec(),
            ignore,
            action,
        });
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
        self.actions.push(VtAction::Escape {
            intermediates: intermediates.to_vec(),
            ignore,
            byte,
        });
    }

    fn hook(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        self.actions.push(VtAction::DcsStart {
            params: Self::collect_params(params),
            intermediates: intermediates.to_vec(),
            ignore,
            action,
        });
    }

    fn put(&mut self, byte: u8) {
        self.actions.push(VtAction::DcsPut(byte));
    }

    fn unhook(&mut self) {
        self.actions.push(VtAction::DcsEnd);
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], bell_terminated: bool) {
        self.actions.push(VtAction::Osc {
            params: params.iter().map(|part| part.to_vec()).collect(),
            bell_terminated,
        });
    }
}
