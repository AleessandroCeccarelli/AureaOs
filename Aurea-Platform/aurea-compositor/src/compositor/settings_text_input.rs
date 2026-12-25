// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard routing for the System Settings text field.
//!
//! While a field is being edited it owns the keyboard: nothing reaches the
//! focused application. The field itself is the technology-independent
//! `SettingsTextFieldController` of the Desktop API; this module only turns
//! key presses into edits and a confirmed text into the page's request.

use aurea_desktop_api::desktop_interaction::{
    DesktopPanelKind, NotificationSettingsRequest, NotificationSettingsSnapshot, SettingsField,
};

use super::AureaCompositor;
use super::keyboard::keysym_to_unicode;

const KEY_BACKSPACE: u32 = 0xff08;
const KEY_RETURN: u32 = 0xff0d;
const KEY_ESCAPE: u32 = 0xff1b;
const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_A: [u32; 2] = [0x61, 0x41];

impl AureaCompositor {
    /// A text field is being edited in an open System Settings panel.
    pub(super) fn settings_text_field_editing(&self) -> bool {
        self.desktop_interactions.active_panel() == Some(DesktopPanelKind::SystemSettings)
            && self
                .desktop_interactions
                .settings_text_field_controller()
                .active()
                .is_some()
    }

    /// Drops an edit whose panel is gone, so it cannot capture the keyboard.
    pub(super) fn discard_stale_settings_text_field(&self) {
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::SystemSettings) {
            self.desktop_interactions
                .settings_text_field_controller()
                .cancel();
        }
    }

    /// Notifications page projection plus the text being typed in its field.
    pub(super) fn notification_settings_view(&self) -> NotificationSettingsSnapshot {
        let mut page = self
            .desktop_interactions
            .notification_settings_controller()
            .snapshot();
        page.server_edit = self
            .desktop_interactions
            .settings_text_field_controller()
            .text_of(SettingsField::PushServer);
        page
    }

    /// Consumes one key press while a field is edited. Returns `true` when the
    /// press belonged to the field (every press does while editing).
    pub(crate) fn handle_settings_text_key(
        &mut self,
        keysym: u32,
        ctrl: bool,
        other_modifier: bool,
    ) -> bool {
        if !self.settings_text_field_editing() {
            return false;
        }
        let field = self.desktop_interactions.settings_text_field_controller();
        match keysym {
            KEY_ESCAPE => field.cancel(),
            KEY_RETURN | KEY_KP_ENTER => {
                if let Some((which, text)) = field.submit() {
                    self.apply_settings_field(which, text);
                }
            }
            KEY_BACKSPACE if ctrl => field.delete_previous_word(),
            KEY_BACKSPACE => field.delete_previous_grapheme(),
            key if ctrl && KEY_A.contains(&key) => field.clear(),
            key if !ctrl && !other_modifier => {
                if let Some(character) = keysym_to_unicode(key) {
                    field.push_character(character);
                }
            }
            _ => {}
        }
        if field.active() == Some(SettingsField::KeyboardLayoutSearch)
            && let Some(query) = field.text_of(SettingsField::KeyboardLayoutSearch)
        {
            self.keyboard_settings.layout_settings.search_query = query;
            self.keyboard_settings.layout_settings.page = 0;
        }
        self.request_all_output_frames();
        true
    }

    /// Turns a confirmed field into the request of the page that owns it.
    fn apply_settings_field(&mut self, field: SettingsField, text: String) {
        match field {
            SettingsField::PushServer => {
                self.desktop_interactions
                    .notification_settings_controller()
                    .request(NotificationSettingsRequest::SetPushServer(text));
            }
            SettingsField::KeyboardLayoutSearch => {
                self.keyboard_settings.layout_settings.search_query = text;
                self.keyboard_settings.layout_settings.page = 0;
                self.request_all_output_frames();
            }
        }
    }
}
