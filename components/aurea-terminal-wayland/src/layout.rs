// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal presentation layout
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical layout metrics for the Fluent-inspired Terminal window.
//!
//! These measurements are independent from physical pixels. The Wayland
//! adapter applies the surface scale when allocating the renderer target.

use crate::LogicalSize;

/// Stable vertical regions of the Terminal window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRegions {
    pub titlebar_height: u16,
    pub menu_height: u16,
    pub tabbar_height: u16,
    pub content_top: u16,
}

impl Default for WindowRegions {
    fn default() -> Self {
        let titlebar_height = 48;
        let menu_height = 44;
        let tabbar_height = 48;
        Self {
            titlebar_height,
            menu_height,
            tabbar_height,
            content_top: titlebar_height + menu_height + tabbar_height,
        }
    }
}

/// Spacing and control metrics shared by the custom window chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChromeMetrics {
    pub window_corner_radius: u16,
    pub titlebar_horizontal_padding: u16,
    pub app_icon_size: u16,
    pub window_control_width: u16,
    pub menu_item_horizontal_padding: u16,
    pub tab_height: u16,
    pub tab_corner_radius: u16,
    pub tab_close_hit_target: u16,
    pub new_tab_button_size: u16,
    pub content_horizontal_padding: u16,
}

impl Default for ChromeMetrics {
    fn default() -> Self {
        Self {
            window_corner_radius: 12,
            titlebar_horizontal_padding: 16,
            app_icon_size: 28,
            window_control_width: 46,
            menu_item_horizontal_padding: 14,
            tab_height: 40,
            tab_corner_radius: 9,
            tab_close_hit_target: 28,
            new_tab_button_size: 36,
            content_horizontal_padding: 0,
        }
    }
}

/// Layout allocation for the terminal grid after subtracting window chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentAllocation {
    pub origin_y: u32,
    pub width: u32,
    pub height: u32,
}

impl ContentAllocation {
    pub fn from_window(size: LogicalSize, regions: WindowRegions) -> Self {
        let origin_y = u32::from(regions.content_top);
        Self {
            origin_y,
            width: size.width,
            height: size.height.saturating_sub(origin_y),
        }
    }
}

/// Menu groups and order are stable presentation contracts; command behavior
/// remains in the semantic dispatcher owned by aurea-terminal-runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuGroup {
    File,
    Edit,
    View,
    Tabs,
    Help,
}

impl MenuGroup {
    pub const ORDERED: [Self; 5] = [
        Self::File,
        Self::Edit,
        Self::View,
        Self::Tabs,
        Self::Help,
    ];
}
