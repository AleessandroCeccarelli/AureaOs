// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tab placement in pixels, independent from drawing.

const MARGIN: f32 = 16.0;
const GAP: f32 = 4.0;
const MAX_TAB_PX: f32 = 220.0;
const MIN_TAB_PX: f32 = 120.0;
/// Width of the close button hit area at the right end of a tab.
pub const CLOSE_AREA_PX: f32 = 40.0;

/// What the layout needs to know about one tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSpec<I> {
    pub id: I,
    pub title: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TabSlot<I> {
    pub id: I,
    pub title: String,
    pub active: bool,
    pub left: f32,
    pub right: f32,
}

impl<I> TabSlot<I> {
    pub fn close_center_x(&self) -> f32 {
        self.right - CLOSE_AREA_PX / 2.0
    }
}

/// Result of a click on the tab row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit<I> {
    Activate(I),
    Close(I),
    Nothing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TabLayout<I> {
    pub slots: Vec<TabSlot<I>>,
}

impl<I: Copy> TabLayout<I> {
    /// Share `width` pixels between tabs; tabs shrink before the row overflows.
    pub fn compute(tabs: &[TabSpec<I>], width: f32) -> Self {
        let count = tabs.len().max(1) as f32;
        let available = width - 2.0 * MARGIN - (count - 1.0) * GAP;
        let tab_width = (available / count).clamp(MIN_TAB_PX, MAX_TAB_PX);
        let slots = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let left = MARGIN + index as f32 * (tab_width + GAP);
                TabSlot {
                    id: tab.id,
                    title: tab.title.clone(),
                    active: tab.active,
                    left,
                    right: left + tab_width,
                }
            })
            .collect();
        Self { slots }
    }

    pub fn hit(&self, x: f32) -> TabHit<I> {
        for slot in &self.slots {
            if x >= slot.left && x < slot.right {
                return if x >= slot.right - CLOSE_AREA_PX {
                    TabHit::Close(slot.id)
                } else {
                    TabHit::Activate(slot.id)
                };
            }
        }
        TabHit::Nothing
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_tab_layout_tests.rs"]
mod tests;
