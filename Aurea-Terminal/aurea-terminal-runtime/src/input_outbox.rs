// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Input that does not fit the session queue yet: a paste of any size.
//!
//! The session accepts bounded chunks into a bounded queue so the UI thread
//! never blocks. A big paste (hundreds of thousands of lines) is therefore
//! kept here and handed over chunk by chunk as the shell consumes it, in
//! order, together with anything typed meanwhile.

use aurea_terminal_core::{SessionError, SessionResult};

/// Upper bound on bytes waiting for the shell (a clipboard can hold far less).
pub(crate) const MAX_PENDING_INPUT_BYTES: usize = 1024 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct InputOutbox {
    bytes: Vec<u8>,
    sent: usize,
}

impl InputOutbox {
    pub(crate) fn is_empty(&self) -> bool {
        self.sent >= self.bytes.len()
    }

    /// Bytes not yet handed to the session.
    pub(crate) fn pending(&self) -> usize {
        self.bytes.len() - self.sent
    }

    /// Queue `data` behind what is already waiting; false when over the bound.
    pub(crate) fn push(&mut self, data: &[u8]) -> bool {
        if self.pending().saturating_add(data.len()) > MAX_PENDING_INPUT_BYTES {
            return false;
        }
        if self.is_empty() {
            self.bytes.clear();
            self.sent = 0;
        }
        self.bytes.extend_from_slice(data);
        true
    }

    pub(crate) fn clear(&mut self) {
        self.bytes = Vec::new();
        self.sent = 0;
    }

    /// Hand over chunks of at most `chunk` bytes until `send` reports a full
    /// queue (not an error: the rest waits for the next call) or all is sent.
    pub(crate) fn flush(
        &mut self,
        chunk: usize,
        mut send: impl FnMut(&[u8]) -> SessionResult<()>,
    ) -> SessionResult<()> {
        while !self.is_empty() {
            let end = (self.sent + chunk).min(self.bytes.len());
            match send(&self.bytes[self.sent..end]) {
                Ok(()) => self.sent = end,
                Err(SessionError::InputQueueFull) => return Ok(()),
                Err(error) => return Err(error),
            }
        }
        // Everything went out: give the memory of a huge paste back.
        if self.bytes.capacity() > 1024 * 1024 {
            self.bytes = Vec::new();
        } else {
            self.bytes.clear();
        }
        self.sent = 0;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/input_outbox_tests.rs"]
mod tests;
