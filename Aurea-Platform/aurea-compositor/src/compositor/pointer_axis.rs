// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer axis and scroll frame delivery.

use aurea_desktop_api::input::{InputAxisDirection, InputAxisSource};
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
    /// Routes scrolling over the Dock center viewport, forwarding all other axes unchanged.
    /// Fixed favorites, system controls and application surfaces retain native Wayland scrolling.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_pointer_axis(
        &mut self,
        horizontal: Option<f64>,
        vertical: Option<f64>,
        horizontal_v120: Option<f64>,
        vertical_v120: Option<f64>,
        source: InputAxisSource,
        horizontal_direction: InputAxisDirection,
        vertical_direction: InputAxisDirection,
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
            .filter(|value| *value != 0.0)
            .or_else(|| finite_axis_value(vertical).filter(|value| *value != 0.0))
            .or_else(|| {
                axis_v120_value(horizontal_v120)
                    .filter(|value| *value != 0)
                    .or_else(|| axis_v120_value(vertical_v120).filter(|value| *value != 0))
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
                        if !window.app_id.is_empty() {
                            ids.insert(window.app_id);
                        }
                    }
                    ids.len()
                };
                if running_count > 0 {
                    let style = self.dock_presentation.style();
                    let dock_at_pointer = self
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
                            let local_x = (pointer_location.x - origin.x as f64) as f32;
                            let local_y = (pointer_location.y - origin.y as f64) as f32
                                - dock_motion.offset_y;
                            if local_x < 0.0
                                || local_x >= size.width as f32
                                || local_y < 0.0
                                || local_y >= size.height as f32
                            {
                                return None;
                            }
                            let dock = style
                                .presentation((size.width as f32, size.height as f32), true)?;
                            // Derive the scroll viewport from the same
                            // canonical geometry used to draw the fixed zones.
                            // The favorite well and system controls stay anchored;
                            // only the space between them accepts Dock scrolling.
                            let favorite_well = dock.quick_launch_well_rect();
                            let system_controls = dock.system_controls_container_rect();
                            let center_left = favorite_well.x + favorite_well.width + 6.0;
                            let center_right = system_controls.x - 6.0;
                            let in_center = center_left < center_right
                                && local_x >= center_left
                                && local_x < center_right
                                && local_y >= dock.surface.y
                                && local_y < dock.surface.y + dock.surface.height;
                            Some((dock, in_center))
                        });
                    if let Some((dock, true)) = dock_at_pointer
                        && let Some(maximum) = dock.running_application_max_scroll(running_count)
                        && maximum > 0.0
                    {
                        let _ = self
                            .dock_presentation
                            .scroll_running_apps_by(delta as f32, maximum);
                        self.request_all_output_frames();
                        return;
                    }
                }
            }
        }

        let horizontal_direction = match horizontal_direction {
            InputAxisDirection::Identical => AxisRelativeDirection::Identical,
            InputAxisDirection::Inverted => AxisRelativeDirection::Inverted,
        };
        let vertical_direction = match vertical_direction {
            InputAxisDirection::Identical => AxisRelativeDirection::Identical,
            InputAxisDirection::Inverted => AxisRelativeDirection::Inverted,
        };
        let source = match source {
            InputAxisSource::Wheel => Some(AxisSource::Wheel),
            InputAxisSource::Finger => Some(AxisSource::Finger),
            InputAxisSource::Continuous => Some(AxisSource::Continuous),
            InputAxisSource::WheelTilt => Some(AxisSource::WheelTilt),
            InputAxisSource::Unknown => None,
        };
        let mut frame = AxisFrame::new(time)
            .relative_direction(Axis::Horizontal, horizontal_direction)
            .relative_direction(Axis::Vertical, vertical_direction);
        if let Some(source) = source {
            frame = frame.source(source);
        }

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
