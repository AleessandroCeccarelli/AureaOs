// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded queue of terminal-to-application replies (DA, DSR, CPR).

/// Upper bound on queued reply bytes. A program that floods requests without
/// reading the answers cannot grow memory without limit.
pub const MAX_PENDING_REPLY_BYTES: usize = 4096;

#[derive(Debug, Clone, Default)]
pub struct ReplyQueue {
    bytes: Vec<u8>,
}

impl ReplyQueue {
    /// Queue one complete reply; drops it whole when it would exceed the bound.
    pub fn push(&mut self, reply: &[u8]) {
        if self.bytes.len() + reply.len() <= MAX_PENDING_REPLY_BYTES {
            self.bytes.extend_from_slice(reply);
        }
    }

    /// Remove and return every queued byte.
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes)
    }

    pub fn clear(&mut self) {
        self.bytes.clear();
    }
}
