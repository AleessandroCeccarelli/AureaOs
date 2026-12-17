// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer axis and scroll frame delivery.

use smithay::{
    backend::input::{Axis, AxisRelativeDirection, AxisSource},
    input::pointer::AxisFrame,
};

use super::AureaCompositor;

fn finite_axis_value(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite())
}

fn axis_v120_value(value: Option<f64>) -> Option<i32> {
    let value = value.filter(|value| value.is_finite())?.round();

    if value < f64::from(i32::MIN) || value > f64::from(i32::MAX) {
        return None;
    }

    Some(value as i32)
}

impl AureaCompositor {
    /// Sends one grouped scroll frame while preserving source, direction and high-resolution wheel data.
    /// Both vertical and horizontal wheel axes are forwarded without desktop-side reinterpretation.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_pointer_axis(
        &mut self,
        horizontal: Option<f64>,
        vertical: Option<f64>,
        horizontal_v120: Option<f64>,
        vertical_v120: Option<f64>,
        source: AxisSource,
        horizontal_direction: AxisRelativeDirection,
        vertical_direction: AxisRelativeDirection,
        time: u32,
    ) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        // The Dock's running-app well is the only desktop-owned scroll target.
        // Fixed favorites and system controls never capture application scroll.
        // Prefer a physical horizontal axis; a vertical wheel is translated to
        // horizontal movement only while the pointer is inside the center well.
        let pointer_location = pointer.current_location();
        let scroll_delta = finite_axis_value(horizontal)
            .or_else(|| finite_axis_value(vertical))
            .or_else(|| {
                axis_v120_value(horizontal_v120)
                    .or_else(|| axis_v120_value(vertical_v120))
                    .map(|value| f64::from(value) / 120.0 * 48.0)
            });
        if let Some(delta) = scroll_delta.filter(|delta| *delta != 0.0) {
            let dock_motion = self
                .dock_presentation
                .dock_presentation(std::time::Instant::now());
            if dock_motion.visible {
                let running_count = {
                    let mut ids = std::collections::HashSet::new();
                    for window in self.dock_windows.snapshot() {
                        if !window.minimized {
                            ids.insert(window.app_id);
                        }
                    }
                    ids.len()
                };
                if running_count > 0 {
                    let style = self.dock_presentation.style();
                    let over_center = self
                        .output_manager
                        .registry()
                        .iter()
                        .filter(|output| output.is_enabled())
                        .find_map(|output| {
                            let bounds = self
                                .output_manager
                                .logical_bounds(output.id())
                                .ok()
                                .flatten()?;
                            let origin = bounds.origin();
                            let size = bounds.size();
                            let dock = style.presentation(
                                (size.width as f32, size.height as f32),
                                true,
                            )?;
                            let center_left = 292.0_f32;
                            let center_right = size.width as f32 - 336.0;
                            let local_x = (pointer_location.x - origin.x as f64) as f32;
                            let local_y = (pointer_location.y - origin.y as f64) as f32
                                - dock_motion.offset_y;
                            Some(
                                local_x >= center_left
                                    && local_x < center_right
                                    && local_y >= dock.surface.y
                                    && local_y < dock.surface.y + dock.surface.height,
                            )
                        })
                        .unwrap_or(false);
                    if over_center {
                        if let Some(dock) = self
                            .output_manager
                            .registry()
                            .iter()
                            .filter(|output| output.is_enabled())
                            .find_map(|output| {
                                let bounds = self
                                    .output_manager
                                    .logical_bounds(output.id())
                                    .ok()
                                    .flatten()?;
                                let size = bounds.size();
                                style.presentation(
                                    (size.width as f32, size.height as f32),
                                    true,
                                )
                            })
                        {
                            if let Some(maximum) = dock.running_application_max_scroll(running_count) {
                                if maximum > 0.0 {
                                    let _ = self.dock_presentation.scroll_running_apps_by(
                                        delta as f32,
                                        maximum,
                                    );
                                    self.request_all_output_frames();
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut frame = AxisFrame::new(time)
            .source(source)
            .relative_direction(Axis::Horizontal, horizontal_direction)
            .relative_direction(Axis::Vertical, vertical_direction);

        if let Some(value) = finite_axis_value(horizontal) {
            frame = frame.value(Axis::Horizontal, value);
        }
        if let Some(value) = finite_axis_value(vertical) {
            frame = frame.value(Axis::Vertical, value);
        }
        if let Some(value) = axis_v120_value(horizontal_v120) {
            frame = frame.v120(Axis::Horizontal, value);
        }
        if let Some(value) = axis_v120_value(vertical_v120) {
            frame = frame.v120(Axis::Vertical, value);
        }

        pointer.axis(self, frame);
        pointer.frame(self);
    }
}
