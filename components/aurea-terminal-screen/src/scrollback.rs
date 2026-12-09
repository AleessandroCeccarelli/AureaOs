// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded scrollback storage, independent from the visible grid.

use std::collections::VecDeque;

use crate::{Cell, text::cells_to_text};

/// Retains lines that have scrolled out of the visible screen.
#[derive(Debug, Clone)]
pub struct Scrollback {
    lines: VecDeque<Vec<Cell>>,
    capacity: usize,
}

impl Scrollback {
    pub fn new(capacity: usize) -> Self {
        Self { lines: VecDeque::with_capacity(capacity.min(4096)), capacity }
    }

    pub fn push(&mut self, line: Vec<Cell>) {
        if self.capacity == 0 { return; }
        if self.lines.len() == self.capacity {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn len(&self) -> usize { self.lines.len() }
    pub fn is_empty(&self) -> bool { self.lines.is_empty() }
    pub fn capacity(&self) -> usize { self.capacity }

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
        self.iter()
            .map(cells_to_text)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellAttributes, CellWidth};

    fn line(value: &str) -> Vec<Cell> {
        value.chars().map(|character| Cell {
            text: character.to_string(),
            width: CellWidth::Single,
            attributes: CellAttributes::default(),
        }).collect()
    }

    #[test]
    fn retains_lines_in_oldest_first_order() {
        let mut scrollback = Scrollback::new(3);
        scrollback.push(line("one"));
        scrollback.push(line("two"));
        assert_eq!(scrollback.line(0).map(cells_to_text), Some("one".into()));
        assert_eq!(scrollback.to_text(), "one\ntwo");
    }

    #[test]
    fn evicts_only_the_oldest_line_at_capacity() {
        let mut scrollback = Scrollback::new(2);
        scrollback.push(line("one"));
        scrollback.push(line("two"));
        scrollback.push(line("three"));
        assert_eq!(scrollback.to_text(), "two\nthree");
        assert_eq!(scrollback.len(), 2);
    }

    #[test]
    fn zero_capacity_retains_nothing() {
        let mut scrollback = Scrollback::new(0);
        scrollback.push(line("discarded"));
        assert!(scrollback.is_empty());
        assert_eq!(scrollback.to_text(), "");
    }
}
