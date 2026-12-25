// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snap Layouts selection and active-window placement.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_snap_layouts_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        // Snap Layouts owns its picker clicks. A selected preset applies
        // only the primary zone to the active window; it never enables
        // Automatic Tiling or rearranges the other windows.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SnapLayouts)
        {
            if button == BTN_LEFT
                && self
                    .tiling_settings
                    .window_management()
                    .snapshot()
                    .snap_enabled
            {
                let selection = self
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
                        let panel = crate::tiling::snap_layout::snap_layout_panel_rect(
                            i32::try_from(size.width).ok()?,
                            i32::try_from(size.height).ok()?,
                        )?;
                        let sx = panel.width as f32 / 256.0;
                        let sy = panel.height as f32 / 160.0;
                        let x = (location.x - origin.x as f64) as f32 - panel.x as f32;
                        let y = (location.y - origin.y as f64) as f32 - panel.y as f32;
                        let preset =
                            crate::tiling::snap_layout::snap_layout_preset_at(x / sx, y / sy)?;
                        let area = crate::tiling::TileRect::new(
                            origin.x,
                            origin.y,
                            size.width,
                            size.height,
                        )?;
                        Some((preset, area))
                    });

                if let Some((preset, area)) = selection
                    && let Some(surface) = self.windowing.window_manager.active_workspace_surface()
                {
                    // The hit-tested card already carries its exact displayed preset.
                    let gap = self.windowing.tiling_configs[self.windowing.window_manager.active_workspace()].gap;
                    if let Some(zone) = preset.primary_zone(area, gap) {
                        // Explicit Snap placement opts this window out of
                        // automatic tiling without changing the workspace policy.
                        self.windowing.window_manager.set_toplevel_floating(&surface, true);
                        if self.windowing.window_manager.set_toplevel_geometry(
                            &surface,
                            (zone.x, zone.y),
                            (zone.width, zone.height),
                        ) {
                            self.synchronize_native_window_geometry(&surface);
                        }
                        self.windowing.window_manager.raise_toplevel(&surface);
                        self.focus_surface(Some(surface));
                    }
                }
            }
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return true;
        }
        false
    }
}
