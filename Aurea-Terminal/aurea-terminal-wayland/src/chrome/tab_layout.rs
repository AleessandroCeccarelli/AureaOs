// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tab placement in cell columns, independent from drawing.

const MAX_TAB_COLUMNS: usize = 24;
const MIN_TAB_COLUMNS: usize = 8;
const NEW_TAB_COLUMNS: usize = 3;

/// What the layout needs to know about one tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSpec<I> {
    pub id: I,
    pub title: String,
    pub active: bool,
}

/// Columns owned by one tab; the last one is the close button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSlot<I> {
    pub id: I,
    pub title: String,
    pub active: bool,
    pub start: usize,
    pub end: usize,
}

impl<I> TabSlot<I> {
    pub fn close_column(&self) -> usize {
        self.end - 2
    }
}

/// Result of a click on the tab strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit<I> {
    Activate(I),
    Close(I),
    NewTab,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabLayout<I> {
    pub slots: Vec<TabSlot<I>>,
    pub new_tab_start: usize,
}

impl<I: Copy> TabLayout<I> {
    /// Share `columns` between tabs; tabs shrink before the strip overflows.
    pub fn compute(tabs: &[TabSpec<I>], columns: usize) -> Self {
        let count = tabs.len().max(1);
        let available = columns.saturating_sub(NEW_TAB_COLUMNS + 1);
        let width = (available / count).clamp(MIN_TAB_COLUMNS, MAX_TAB_COLUMNS);
        let mut start = 1;
        let slots = tabs
            .iter()
            .map(|tab| {
                let slot = TabSlot {
                    id: tab.id,
                    title: tab.title.clone(),
                    active: tab.active,
                    start,
                    end: start + width,
                };
                start += width + 1;
                slot
            })
            .collect();
        Self {
            slots,
            new_tab_start: start,
        }
    }

    pub fn hit(&self, column: usize) -> TabHit<I> {
        for slot in &self.slots {
            if column >= slot.start && column < slot.end {
                return if column + 2 >= slot.end {
                    TabHit::Close(slot.id)
                } else {
                    TabHit::Activate(slot.id)
                };
            }
        }
        if column >= self.new_tab_start && column < self.new_tab_start + NEW_TAB_COLUMNS {
            TabHit::NewTab
        } else {
            TabHit::Nothing
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_tab_layout_tests.rs"]
mod tests;
