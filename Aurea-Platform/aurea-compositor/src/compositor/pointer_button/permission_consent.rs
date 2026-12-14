// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application permission consent modal hit testing and input ownership.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_permission_consent_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        if state != ButtonState::Pressed
            || !is_desktop_context_button(button)
            || self.desktop_interactions.active_panel()
                != Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ApplicationPermissionConsent)
        {
            return false;
        }

        let request = self.desktop_interactions.permission_consent();
        let control = self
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
                let output_x = location.x - origin.x as f64;
                let output_y = location.y - origin.y as f64;
                if output_x < 0.0
                    || output_y < 0.0
                    || output_x >= size.width as f64
                    || output_y >= size.height as f64
                {
                    return None;
                }
                let panel_width = (size.width as f32 * 0.75).clamp(1.0, 960.0);
                let panel_height =
                    (panel_width * 62.0 / 75.0).min((size.height as f32 - 32.0).max(1.0));
                let left = (size.width as f32 - panel_width) / 2.0;
                let top = (size.height as f32 - panel_height) / 2.0;
                let sx = panel_width / 256.0;
                let sy = panel_height / 160.0;
                let x = (location.x - origin.x as f64) as f32 - left;
                let y = (location.y - origin.y as f64) as f32 - top;
                let inside = x >= 0.0 && x < panel_width && y >= 0.0 && y < panel_height;
                if !inside {
                    return Some(request.as_ref().map(|request| {
                        DesktopInteraction::DenyApplicationPermission {
                            request_id: request.request_id,
                        }
                    }));
                }
                if button != BTN_LEFT {
                    return Some(None);
                }
                if (24.0 * sx..124.0 * sx).contains(&x) && (118.0 * sy..140.0 * sy).contains(&y) {
                    Some(Some(DesktopInteraction::ApproveApplicationPermission {
                        request_id: request.as_ref()?.request_id,
                    }))
                } else if (132.0 * sx..232.0 * sx).contains(&x)
                    && (118.0 * sy..140.0 * sy).contains(&y)
                {
                    Some(Some(DesktopInteraction::DenyApplicationPermission {
                        request_id: request.as_ref()?.request_id,
                    }))
                } else {
                    Some(None)
                }
            });

        if let Some(Some(interaction)) = control {
            if let Err(error) = self.desktop_interactions.send(interaction) {
                tracing::debug!("Shell permission-consent receiver is unavailable: {error}");
            }
        }

        self.desktop_panel_consumed_buttons.insert((device, button));
        self.request_all_output_frames();
        true
    }
}
