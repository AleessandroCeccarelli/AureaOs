// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling of the System Settings sidebar and of the Notifications
//! page. Rectangles come from `aurea_desktop_api::desktop_interaction`.

use aurea_desktop_api::desktop_interaction::notification_settings_layout::{
    self, NotificationSettingsHit, hit_test,
};
use aurea_desktop_api::desktop_interaction::settings_sidebar_layout::section_at;
use aurea_desktop_api::desktop_interaction::{
    DesktopPanelKind, NotificationSettingsRequest, SettingsField, SettingsSection,
};

use super::*;

impl AureaCompositor {
    /// Position of `location` in the 960 x 600 Settings panel space.
    fn settings_panel_point(
        &self,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> Option<(f32, f32)> {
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
                let size = bounds.size();
                // Same panel geometry as the other System Settings hit maps.
                let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                let panel_height =
                    (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                let left = (size.width as f32 - panel_width) / 2.0;
                let top = (size.height as f32 - panel_height) / 2.0;
                let x = ((location.x - origin.x as f64) as f32 - left) / (panel_width / 960.0);
                let y = ((location.y - origin.y as f64) as f32 - top) / (panel_height / 600.0);
                ((0.0..960.0).contains(&x) && (0.0..600.0).contains(&y)).then_some((x, y))
            })
    }

    /// Sidebar navigation and the Notifications page controls. Returns `true`
    /// when the press was consumed.
    pub(super) fn handle_notification_settings_press(
        &mut self,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> bool {
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::SystemSettings) {
            return false;
        }
        let text_field = self.desktop_interactions.settings_text_field_controller();
        let Some(point) = self.settings_panel_point(location) else {
            text_field.cancel();
            return false;
        };
        // A press anywhere but on the edited field ends the edit; the press
        // itself still reaches whatever control it landed on.
        let on_field = self.desktop_interactions.settings_section()
            == SettingsSection::Notifications
            && notification_settings_layout::server_field().contains(point);
        if !on_field {
            text_field.cancel();
        }
        if let Some(section) = section_at(point) {
            if section != self.desktop_interactions.settings_section() {
                let _ = self.desktop_interactions.open_settings_section(section);
                self.request_all_output_frames();
            }
            return true;
        }
        if self.desktop_interactions.settings_section() != SettingsSection::Notifications {
            return false;
        }
        let controller = self.desktop_interactions.notification_settings_controller();
        let page = controller.snapshot();
        match hit_test(point, page.push_apps.len(), page.push_available) {
            Some(NotificationSettingsHit::DoNotDisturb) => {
                controller.request(NotificationSettingsRequest::SetDoNotDisturb(
                    !page.do_not_disturb,
                ));
            }
            Some(NotificationSettingsHit::PushServerField) => {
                if text_field.active() != Some(SettingsField::PushServer) {
                    controller.set_server_rejected(false);
                    text_field.begin(SettingsField::PushServer, &page.push_server);
                }
            }
            Some(NotificationSettingsHit::RemoveApp(index)) => {
                let Some(entry) = page.push_apps.get(index) else {
                    return true;
                };
                controller.request(NotificationSettingsRequest::RemovePushApp {
                    app: entry.app.clone(),
                    token: entry.token.clone(),
                });
            }
            None => return false,
        }
        self.request_all_output_frames();
        true
    }
}
