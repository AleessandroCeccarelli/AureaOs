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

        // The Clipboard panel owns vertical wheel/touchpad scrolling while the
        // pointer is over its surface. Outside it, normal Wayland delivery is unchanged.
        if self.desktop_interactions.active_panel()
            == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory)
            && let Some(delta) = finite_axis_value(vertical)
            && delta.abs() >= 1.0
        {
            let location = pointer.current_location();
            let over_clipboard_panel = self
                .output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .any(|output| {
                    let Some(bounds) = self.output_manager.logical_bounds(output.id()).ok().flatten() else {
                        return false;
                    };
                    let origin = bounds.origin();
                    let size = bounds.size();
                    let panel_width = (size.width as f32 * 0.42).clamp(1.0, 560.0);
                    let panel_height = (panel_width * 58.0 / 42.0)
                        .min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let x = (location.x - origin.x as f64) as f32;
                    let y = (location.y - origin.y as f64) as f32;
                    x >= left && x < left + panel_width && y >= top && y < top + panel_height
                });
            if over_clipboard_panel {
                let rows = (delta.abs() / 8.0).ceil().max(1.0) as isize;
                let rows = if delta > 0.0 { rows } else { -rows };
                if self.desktop_interactions.scroll_clipboard_history(rows) {
                    self.request_all_output_frames();
                }
                return;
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
