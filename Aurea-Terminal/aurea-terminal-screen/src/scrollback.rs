// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded scrollback storage, independent from the visible grid.

use std::collections::VecDeque;

use std::mem::size_of;

use crate::{Cell, text::cells_to_text};

/// Default retained history budget per terminal session (cell metadata + text).
pub const DEFAULT_SCROLLBACK_BYTE_BUDGET: usize = 512 * 1024 * 1024;

/// Retains lines that have scrolled out of the visible screen.
#[derive(Debug, Clone)]
pub struct Scrollback {
    lines: VecDeque<Vec<Cell>>,
    capacity: usize,
    byte_budget: usize,
    retained_bytes: usize,
    evicted_lines: u64,
    evicted_bytes: u64,
}

impl Scrollback {
    pub fn new(capacity: usize) -> Self {
        Self::with_limits(capacity, DEFAULT_SCROLLBACK_BYTE_BUDGET)
    }

    /// Construct history with explicit line and approximate resident-byte limits.
    pub fn with_limits(capacity: usize, byte_budget: usize) -> Self {
        Self {
            lines: VecDeque::with_capacity(capacity.min(4096)),
            capacity,
            byte_budget,
            retained_bytes: 0,
            evicted_lines: 0,
            evicted_bytes: 0,
        }
    }

    /// Retain a complete row, evicting oldest rows until both limits are met.
    /// A row larger than the entire budget is rejected rather than truncated.
    pub fn push(&mut self, line: Vec<Cell>) {
        let bytes = line_storage_bytes(&line);
        if self.capacity == 0 {
            self.record_eviction(bytes);
            return;
        }
        if bytes > self.byte_budget {
            self.record_eviction(bytes);
            return;
        }
        while self.lines.len() >= self.capacity
            || self.retained_bytes.saturating_add(bytes) > self.byte_budget
        {
            let Some(oldest) = self.lines.pop_front() else {
                break;
            };
            let old_bytes = line_storage_bytes(&oldest);
            self.retained_bytes = self.retained_bytes.saturating_sub(old_bytes);
            self.record_eviction(old_bytes);
        }
        self.retained_bytes = self.retained_bytes.saturating_add(bytes);
        self.lines.push_back(line);
    }

    fn record_eviction(&mut self, bytes: usize) {
        self.evicted_lines = self.evicted_lines.saturating_add(1);
        self.evicted_bytes = self.evicted_bytes.saturating_add(bytes as u64);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.retained_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
    pub fn capacity(&self) -> usize {
        self.capacity
    }
    /// Approximate retained allocation: cell structs plus each grapheme's
    /// string capacity. Container allocator overhead is intentionally excluded.
    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }
    pub fn byte_budget(&self) -> usize {
        self.byte_budget
    }
    /// Number of complete rows evicted or rejected by either retention limit.
    pub fn evicted_lines(&self) -> u64 {
        self.evicted_lines
    }
    pub fn evicted_bytes(&self) -> u64 {
        self.evicted_bytes
    }

    /// Return one retained line by its oldest-first index.
    pub fn line(&self, index: usize) -> Option<&[Cell]> {
        self.lines.get(index).map(Vec::as_slice)
    }

    /// Iterate retained lines from oldest to newest.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &[Cell]> {
        self.lines.iter().map(Vec::as_slice)
    }

    /// Export every retained line without applying an additional line limit.
    pub fn to_text(&self) -> String {
        let mut output = String::new();
        for (index, line) in self.iter().enumerate() {
            if index > 0 {
                output.push('\n');
            }
            output.push_str(&cells_to_text(line));
        }
        output
    }
}

fn line_storage_bytes(line: &[Cell]) -> usize {
    size_of::<Vec<Cell>>().saturating_add(line.iter().fold(0usize, |total, cell| {
        total
            .saturating_add(size_of::<Cell>())
            .saturating_add(cell.text.capacity())
    }))
}

#[cfg(test)]
#[path = "../tests/unit/scrollback_tests.rs"]
mod tests;
