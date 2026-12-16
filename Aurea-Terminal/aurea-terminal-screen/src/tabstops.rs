// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Horizontal tab stops (HTS, TBC, HT, CHT, CBT).

const DEFAULT_TAB_WIDTH: usize = 8;

#[derive(Debug, Clone)]
pub struct TabStops {
    stops: Vec<bool>,
}

impl TabStops {
    pub fn new(columns: usize) -> Self {
        Self {
            stops: (0..columns).map(Self::is_default_stop).collect(),
        }
    }

    fn is_default_stop(column: usize) -> bool {
        column != 0 && column.is_multiple_of(DEFAULT_TAB_WIDTH)
    }

    /// Resize to `columns`, keeping existing stops and adding default stops to new columns.
    pub fn resize(&mut self, columns: usize) {
        let old = self.stops.len();
        self.stops.resize(columns, false);
        for (column, stop) in self.stops.iter_mut().enumerate().skip(old) {
            *stop = Self::is_default_stop(column);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.stops.len());
    }

    pub fn set(&mut self, column: usize) {
        if let Some(stop) = self.stops.get_mut(column) {
            *stop = true;
        }
    }

    pub fn clear(&mut self, column: usize) {
        if let Some(stop) = self.stops.get_mut(column) {
            *stop = false;
        }
    }

    pub fn clear_all(&mut self) {
        self.stops.fill(false);
    }

    /// Column of the stop `count` positions after `from`, or the last column.
    pub fn forward(&self, from: usize, count: usize) -> usize {
        let last = self.stops.len().saturating_sub(1);
        let mut column = from;
        for _ in 0..count.max(1) {
            column = (column + 1..self.stops.len())
                .find(|candidate| self.stops[*candidate])
                .unwrap_or(last);
        }
        column.min(last)
    }

    /// Column of the stop `count` positions before `from`, or column zero.
    pub fn backward(&self, from: usize, count: usize) -> usize {
        let mut column = from.min(self.stops.len().saturating_sub(1));
        for _ in 0..count.max(1) {
            column = (0..column)
                .rev()
                .find(|candidate| self.stops[*candidate])
                .unwrap_or(0);
        }
        column
    }
}

#[cfg(test)]
#[path = "../tests/unit/tabstops_tests.rs"]
mod tests;
