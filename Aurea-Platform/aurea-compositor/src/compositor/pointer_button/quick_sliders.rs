// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling of the Quick Settings sliders: press on a track starts a
//! drag, motion keeps reporting the level, release ends it. Geometry comes
//! from `quick_sliders_layout` and `quick_tiles_layout`, shared with drawing.

use aurea_desktop_api::desktop_interaction::DesktopPanelKind;
use aurea_desktop_api::desktop_interaction::quick_sliders_layout::{
    QuickSliderHit, hit_test, percent_at,
};
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{panel_point, panel_rect};

use super::*;

impl AureaCompositor {
    /// Reference-space position of `location` on the panel of the output it is
    /// over. `clamped` keeps the position even outside the panel (for drags).
    fn quick_panel_reference_x(
        &self,
        location: crate::compositor::pointer_location::PointerLocation,
        clamped: bool,
    ) -> Option<(f32, f32)> {
        let style = self.dock_presentation.style();
        self.display.output_manager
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
                let size = (bounds.size().width as f32, bounds.size().height as f32);
                let dock_surface = style.presentation(size, true).map(|dock| dock.surface);
                let panel = panel_rect(size, dock_surface);
                let point = (
                    (location.x - origin.x as f64) as f32,
                    (location.y - origin.y as f64) as f32,
                );
                if clamped {
                    // Only the horizontal position matters while dragging.
                    let on_output = point.0 >= 0.0
                        && point.1 >= 0.0
                        && point.0 <= size.0
                        && point.1 <= size.1;
                    return on_output.then(|| {
                        (
                            (point.0 - panel.x) * aurea_desktop_api::desktop_interaction::quick_tiles_layout::REFERENCE_WIDTH / panel.width,
                            0.0,
                        )
                    });
                }
                panel_point(panel, point)
            })
    }

    /// Handles a primary press. Returns `true` when it landed on a slider row.
    pub(super) fn handle_quick_sliders_press(
        &mut self,
        device: InputDeviceId,
        button: u32,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> bool {
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::DockQuickSettings) {
            return false;
        }
        let sliders = self.desktop_interactions.quick_sliders_controller();
        let snapshot = sliders.snapshot();
        let Some(point) = self.quick_panel_reference_x(location, false) else {
            return false;
        };
        let Some(hit) = hit_test(&snapshot, point) else {
            return false;
        };
        match hit {
            QuickSliderHit::MuteIcon => sliders.toggle_volume_mute(),
            QuickSliderHit::Track(slider) => {
                sliders.begin_drag(slider);
                if let Some(percent) = percent_at(&snapshot, slider, point.0) {
                    sliders.set_level(slider, percent);
                }
            }
        }
        // The matching release must not reach a window underneath.
        self.pointing.desktop_panel_consumed_buttons.insert((device, button));
        self.request_all_output_frames();
        true
    }

    /// Follows the pointer while a slider is dragged.
    pub(crate) fn update_quick_slider_drag(
        &mut self,
        location: crate::compositor::pointer_location::PointerLocation,
    ) {
        let sliders = self.desktop_interactions.quick_sliders_controller();
        let Some(slider) = sliders.dragging() else {
            return;
        };
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::DockQuickSettings) {
            sliders.end_drag();
            return;
        }
        if let Some((x, _)) = self.quick_panel_reference_x(location, true) {
            if let Some(percent) = percent_at(&sliders.snapshot(), slider, x) {
                sliders.set_level(slider, percent);
            }
        }
        self.request_all_output_frames();
    }

    pub(crate) fn end_quick_slider_drag(&mut self) {
        self.desktop_interactions
            .quick_sliders_controller()
            .end_drag();
    }
}
