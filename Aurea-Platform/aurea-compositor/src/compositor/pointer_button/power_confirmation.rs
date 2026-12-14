// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Power confirmation modal hit testing and pointer ownership.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_power_confirmation_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        // The Power Confirmation panel owns its two explicit controls.
        // Clicks elsewhere in the modal are consumed and cannot reach windows.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::PowerConfirmation)
            && self
                .desktop_interactions
                .power_confirmation()
                .is_some_and(|request| {
                    request.state
                        == aurea_desktop_api::power::PowerRequestState::AwaitingConfirmation
                })
        {
            let location = location;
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
                    let panel_width = (size.width as f32 * 0.75).clamp(1.0, 960.0);
                    let panel_height =
                        (panel_width * 62.0 / 75.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let horizontal_scale = panel_width / 256.0;
                    let vertical_scale = panel_height / 160.0;
                    let x = (location.x - origin.x as f64) as f32 - left;
                    let y = (location.y - origin.y as f64) as f32 - top;
                    let in_confirm = (24.0 * horizontal_scale..124.0 * horizontal_scale)
                        .contains(&x)
                        && (119.0 * vertical_scale..151.0 * vertical_scale).contains(&y);
                    let in_cancel = (132.0 * horizontal_scale..232.0 * horizontal_scale)
                        .contains(&x)
                        && (119.0 * vertical_scale..151.0 * vertical_scale).contains(&y);
                    if in_confirm {
                        Some(DesktopInteraction::ConfirmPowerRequest)
                    } else if in_cancel {
                        Some(DesktopInteraction::CancelPowerRequest)
                    } else {
                        None
                    }
                });
            if button == BTN_LEFT
                && let Some(interaction) = control
                && self.desktop_interactions.send(interaction).is_err()
            {
                tracing::debug!("Shell power confirmation receiver is no longer available");
            }
            self.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return true;
        }
        false
    }
}
