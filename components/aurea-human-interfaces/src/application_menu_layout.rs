// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical geometry for application menu bars and dropdown surfaces.
//! Text widths come from the active renderer; no font or graphics backend is required.

use crate::application_menu::ApplicationMenuPresentation;
use crate::geometry::{Point, Rect};
use crate::menus::{MenuItemLayout, MenuMetrics};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationMenuBarMetrics {
    pub height: u32,
    pub horizontal_padding: u32,
    pub item_gap: u32,
}

impl Default for ApplicationMenuBarMetrics {
    fn default() -> Self {
        Self {
            height: 40,
            horizontal_padding: 12,
            item_gap: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuBarLayout {
    pub bounds: Rect,
    pub items: Vec<Rect>,
}

impl ApplicationMenuBarLayout {
    /// Widths must follow the canonical order of the localized menu categories.
    pub fn new(
        bounds: Rect,
        metrics: ApplicationMenuBarMetrics,
        measured_widths: &[u32],
    ) -> Option<Self> {
        if bounds.size.is_empty()
            || bounds.size.height < metrics.height
            || measured_widths.is_empty()
        {
            return None;
        }
        let mut x = bounds
            .origin
            .x
            .checked_add(i32::try_from(metrics.horizontal_padding).ok()?)?;
        let y = bounds
            .origin
            .y
            .checked_add(i32::try_from((bounds.size.height - metrics.height) / 2).ok()?)?;
        let right_edge = bounds
            .origin
            .x
            .checked_add(i32::try_from(bounds.size.width).ok()?)?;
        let mut items = Vec::with_capacity(measured_widths.len());
        for (index, width) in measured_widths.iter().copied().enumerate() {
            if width == 0 {
                return None;
            }
            let item_width = width.checked_add(metrics.horizontal_padding.checked_mul(2)?)?;
            let item = Rect::new(x, y, item_width, metrics.height);
            let right = x.checked_add(i32::try_from(item_width).ok()?)?;
            if right > right_edge {
                return None;
            }
            items.push(item);
            x = right;
            if index + 1 < measured_widths.len() {
                x = x.checked_add(i32::try_from(metrics.item_gap).ok()?)?;
            }
        }
        Some(Self { bounds, items })
    }

    /// Returns the canonical menu index under the pointer.
    pub fn menu_at(&self, point: crate::geometry::Point) -> Option<usize> {
        self.items.iter().position(|item| item.contains(point))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationDropdownRowLayout {
    /// Complete semantic row content; renderers never need to re-join rows
    /// with a separately flattened menu model.
    pub item: crate::application_menu::ApplicationMenuItemPresentation,
    /// Zero-based index of the source group, including gaps from empty groups.
    pub group_index: usize,
    pub layout: MenuItemLayout,
}

/// A complete frame-ready dropdown row: immutable content and geometry
/// combined with the current pointer/keyboard visual state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationDropdownRowPresentation {
    pub item: crate::application_menu::ApplicationMenuItemPresentation,
    pub group_index: usize,
    pub layout: MenuItemLayout,
    pub visual_state: crate::menus::MenuItemVisualState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationDropdownLayout {
    pub bounds: Rect,
    pub rows: Vec<ApplicationDropdownRowLayout>,
    pub separators: Vec<Rect>,
}

/// Geometry and text measurements used to build one application dropdown.
#[derive(Debug, Clone, Copy)]
pub struct ApplicationDropdownLayoutConfig<'a> {
    pub origin: Point,
    pub width: u32,
    pub metrics: MenuMetrics,
    pub measured_label_widths: &'a [u32],
    pub shortcut_column_width: Option<u32>,
    pub group_gap: u32,
}

impl ApplicationDropdownLayout {
    /// Label widths follow flattened group order. One maximum shortcut width
    /// is reserved by every row, while only commands with shortcuts draw text.
    pub fn new(
        menu: &ApplicationMenuPresentation,
        config: ApplicationDropdownLayoutConfig<'_>,
    ) -> Option<Self> {
        let ApplicationDropdownLayoutConfig {
            origin: Point {
                x: origin_x,
                y: origin_y,
            },
            width,
            metrics,
            measured_label_widths,
            shortcut_column_width,
            group_gap,
        } = config;
        if width == 0 || metrics.row_height == 0 {
            return None;
        }
        let item_count: usize = menu.groups.iter().map(|group| group.items.len()).sum();
        if item_count == 0 || measured_label_widths.len() != item_count {
            return None;
        }
        let separator_count = menu
            .groups
            .iter()
            .filter(|group| !group.items.is_empty())
            .count()
            .saturating_sub(1);
        let rows_height = u32::try_from(item_count)
            .ok()?
            .checked_mul(metrics.row_height)?;
        let height = rows_height.checked_add(
            u32::try_from(separator_count)
                .ok()?
                .checked_mul(group_gap)?,
        )?;
        let bounds = Rect::new(origin_x, origin_y, width, height);
        let mut rows = Vec::with_capacity(item_count);
        let mut separators = Vec::with_capacity(separator_count);
        let mut y = origin_y;
        let mut measured_index = 0usize;
        let mut seen_group = false;

        for (group_index, group) in menu.groups.iter().enumerate() {
            if group.items.is_empty() {
                continue;
            }
            if seen_group {
                let inset = metrics.horizontal_padding.min(width / 2);
                let separator_width = width.checked_sub(inset.checked_mul(2)?)?;
                if separator_width == 0 {
                    return None;
                }
                separators.push(Rect::new(
                    origin_x.checked_add(i32::try_from(inset).ok()?)?,
                    y.checked_add(i32::try_from(group_gap / 2).ok()?)?,
                    separator_width,
                    1,
                ));
                y = y.checked_add(i32::try_from(group_gap).ok()?)?;
            }
            seen_group = true;
            for item in &group.items {
                let row = Rect::new(origin_x, y, width, metrics.row_height);
                let layout = item.layout_in_shared_column(
                    row,
                    metrics,
                    measured_label_widths[measured_index],
                    shortcut_column_width,
                )?;
                rows.push(ApplicationDropdownRowLayout {
                    item: *item,
                    group_index,
                    layout,
                });
                measured_index += 1;
                y = y.checked_add(i32::try_from(metrics.row_height).ok()?)?;
            }
        }
        Some(Self {
            bounds,
            rows,
            separators,
        })
    }

    /// Resolve every row into one frame-ready value. Row indices are
    /// flattened in the same order used by the interaction controller.
    /// Checked, hovered and pressed indices are supplied by the owning app.
    pub fn present_rows(
        &self,
        state: &crate::application_menu_interaction::ApplicationMenuBarState,
        menu_index: usize,
        menus: &[ApplicationMenuPresentation],
        hovered_row: Option<usize>,
        pressed_row: Option<usize>,
        checked_rows: &[usize],
    ) -> Vec<ApplicationDropdownRowPresentation> {
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| ApplicationDropdownRowPresentation {
                item: row.item,
                group_index: row.group_index,
                layout: row.layout,
                visual_state: state.item_visual_state(
                    menu_index,
                    index,
                    menus,
                    hovered_row.map(|row| (menu_index, row)),
                    pressed_row.map(|row| (menu_index, row)),
                    checked_rows.contains(&index),
                ),
            })
            .collect()
    }

    /// Returns the flattened row index under the pointer.
    pub fn row_at(&self, point: crate::geometry::Point) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row.layout.contains_pointer(point))
    }
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_layout_tests.rs"]
mod tests;
