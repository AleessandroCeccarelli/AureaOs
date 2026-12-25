// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor-side Dock visibility manager.

use super::super::AureaCompositor;
use smithay::utils::Point;

impl AureaCompositor {
    /// Updates Auto-hide reveal from the global pointer location.
    ///
    /// The edge trigger is evaluated against each enabled output's own logical
    /// bounds, so adjacent and vertically stacked monitors do not share a
    /// guessed origin. Once revealed, the Dock remains available while the
    /// pointer is in its lower 80 logical-pixel interaction band.
    pub(in crate::compositor) fn update_dock_reveal(
        &self,
        location: Point<f64, smithay::utils::Logical>,
    ) {
        use aurea_desktop_api::desktop::DockPresentationMode;

        let style = self.dock_presentation.style();
        let visible = match style.mode {
            DockPresentationMode::AlwaysVisible => true,
            DockPresentationMode::Intelligent => {
                if !self.windowing.window_manager.active_window_is_fullscreen() {
                    true
                } else {
                    self.display.output_manager
                        .registry()
                        .iter()
                        .filter(|output| output.is_enabled())
                        .filter_map(|output| {
                            let bounds = self
                                .output_manager
                                .logical_bounds(output.id())
                                .ok()
                                .flatten()?;
                            let origin = bounds.origin();
                            let size = bounds.size();
                            let bottom = origin.y as f64 + f64::from(size.height);
                            let left = origin.x as f64;
                            let right = left + f64::from(size.width);
                            Some(
                                location.x >= left
                                    && location.x < right
                                    && location.y >= bottom - 2.0
                                    && location.y <= bottom,
                            )
                        })
                        .any(|at_edge| at_edge)
                }
            }
            DockPresentationMode::AutoHide => self
                .output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .filter_map(|output| {
                    let bounds = self
                        .output_manager
                        .logical_bounds(output.id())
                        .ok()
                        .flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    let left = origin.x as f64;
                    let top = origin.y as f64;
                    let right = left + f64::from(size.width);
                    let bottom = top + f64::from(size.height);
                    let inside = location.x >= left
                        && location.x < right
                        && location.y >= top
                        && location.y <= bottom;
                    if !inside {
                        return None;
                    }
                    let edge_reveal = location.y >= bottom - 2.0;
                    let dock_hover = location.y >= bottom - 80.0;
                    Some(edge_reveal || dock_hover)
                })
                .any(|revealed| revealed),
        };
        self.dock_presentation.set_dock_visible(visible);
    }
}
