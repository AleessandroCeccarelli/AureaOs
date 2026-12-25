// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard initialization, input handling, focus and global shortcuts.

use std::{ffi::c_uint, io};

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_keysym_to_utf32(keysym: c_uint) -> c_uint;
}

pub(super) fn keysym_to_unicode(keysym: u32) -> Option<char> {
    // SAFETY: xkb_keysym_to_utf32 is a pure conversion function.
    let codepoint = unsafe { xkb_keysym_to_utf32(keysym) };
    char::from_u32(codepoint).filter(|character| !character.is_control())
}

use smithay::{
    backend::input::{KeyState, Keycode},
    input::keyboard::{FilterResult, KeyboardTarget, ModifiersState, XkbConfig},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::SERIAL_COUNTER,
};

use aurea_desktop_api::keyboard::KeyboardLayoutId;

use super::AureaCompositor;

/// AureaOS-owned logical key transition, independent of the Linux/Wayland adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AureaKeyState {
    Pressed,
    Released,
}

impl From<AureaKeyState> for KeyState {
    fn from(state: AureaKeyState) -> Self {
        match state {
            AureaKeyState::Pressed => Self::Pressed,
            AureaKeyState::Released => Self::Released,
        }
    }
}


// Wayland repeat parameters: initial delay in milliseconds, then repeats per second.
// Keep Smithay as the single repeat scheduler until AureaOS keyboard settings
// provide a live, persisted repeat policy.
const KEYBOARD_REPEAT_DELAY_MS: i32 = 200;
const KEYBOARD_REPEAT_RATE_HZ: i32 = 25;

impl AureaCompositor {
    /// Initializes the Wayland keyboard using Smithay's default XKB layout.
    pub fn initialize_keyboard(&mut self) -> io::Result<()> {
        if self.seat.get_keyboard().is_none() {
            self.seat
                .add_keyboard(
                    XkbConfig::default(),
                    KEYBOARD_REPEAT_DELAY_MS,
                    KEYBOARD_REPEAT_RATE_HZ,
                )
                .map_err(io::Error::other)?;
        }

        self.apply_saved_num_lock_state();

        Ok(())
    }

    /// Applies a validated software-managed XKB layout to the seat keyboard.
    ///
    /// The caller is responsible for persisting the user's selection. This method
    /// only changes the active compositor keymap.
    pub fn set_keyboard_layout(&mut self, layout: &KeyboardLayoutId) -> io::Result<()> {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return Err(io::Error::other(
                "The compositor keyboard is not initialized",
            ));
        };

        keyboard
            .set_xkb_config(
                self,
                XkbConfig {
                    layout: layout.layout(),
                    variant: layout.variant().unwrap_or(""),
                    ..XkbConfig::default()
                },
            )
            .map_err(io::Error::other)?;

        // Replacing the XKB keymap also replaces its modifier state. Restore
        // AureaOS's default Num Lock state after applying the selected layout.
        self.apply_saved_num_lock_state();

        Ok(())
    }

    /// Applies the saved Num Lock preference to the active XKB keyboard state.
    ///
    /// A missing preference defaults to numeric input enabled. The physical
    /// Num Lock key remains fully functional and can change the saved choice.
    fn apply_saved_num_lock_state(&mut self) {
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_modifier_state(ModifiersState {
                num_lock: self.keyboard.num_lock_store.enabled(),
                ..ModifiersState::default()
            });

            // Smithay 0.7.0 updates the XKB state but does not expose the
            // newer KeyboardHandle::advertise_modifier_state helper. Notify
            // the focused Wayland target directly using the public trait.
            if let Some(focus) = keyboard.current_focus() {
                let seat = self.seat.clone();
                focus.modifiers(
                    &seat,
                    self,
                    keyboard.modifier_state(),
                    SERIAL_COUNTER.next_serial(),
                );
            }
        }
    }

    /// Bridges AureaOS logical-seat XKB modifiers into the existing single
    /// Smithay wl_keyboard adapter before delivering one logical key transition.
    /// The snapshot represents modifiers immediately before this key transition,
    /// allowing Smithay to apply modifier and lock-key actions exactly once.
    ///
    /// The native XKB state remains authoritative for cross-device modifiers;
    /// Smithay continues to own the already-published Wayland seat resource.
    #[cfg(feature = "drm")]
    pub fn handle_native_keyboard_input(
        &mut self,
        keycode: Keycode,
        state: AureaKeyState,
        time_millis: u32,
        modifiers: aurea_input_linux::XkbModifierSnapshot,
    ) {
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_modifier_state(ModifiersState {
                shift: modifiers.shift,
                ctrl: modifiers.control,
                alt: modifiers.alt,
                logo: modifiers.logo,
                caps_lock: modifiers.caps_lock,
                num_lock: modifiers.num_lock,
                iso_level3_shift: modifiers.iso_level3_shift,
                iso_level5_shift: modifiers.iso_level5_shift,
                ..ModifiersState::default()
            });
        }
        self.handle_keyboard_input(keycode, state.into(), time_millis);
    }

    /// Feeds one backend key event through the compositor shortcut filter and
    /// forwards unhandled events to the focused Wayland client.
    pub fn handle_keyboard_input(&mut self, keycode: Keycode, state: KeyState, time_millis: u32) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };

        // A Compose sequence belongs to the modal picker only. If the panel
        // was dismissed by pointer or another action, discard any pending
        // dead-key sequence before processing ordinary application input.
        if self.desktop_interactions.active_panel()
            != Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::EmojiPicker)
            && let Some(compose) = self.keyboard.emoji_compose.as_mut()
        {
            compose.reset();
        }

        self.discard_stale_settings_text_field();

        let serial = SERIAL_COUNTER.next_serial();
        let mut num_lock_toggled = false;
        let keycode_identity = keycode.to_string();

        keyboard.input(
            self,
            keycode,
            state,
            serial,
            time_millis,
            |compositor, modifiers, key| {
                // The system credential surface owns the keyboard while active.
                // No key event is forwarded to the focused Wayland application.
                if compositor.desktop_interactions.secret_input_controller().is_active() {
                    if state == KeyState::Pressed {
                        let controller = compositor.desktop_interactions.secret_input_controller();
                        let raw = key.modified_sym().raw();
                        match raw {
                            0xff1b => controller.cancel(),
                            0xff08 => { controller.backspace(); }
                            0xff0d | 0xff8d => { let _ = controller.submit(); }
                            _ => {
                                if let Some(character) = keysym_to_unicode(raw) {
                                    controller.push_character(character);
                                }
                            }
                        }
                        compositor.request_all_output_frames();
                    }
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                // Never leave key capture armed after the user leaves its Settings page.
                if compositor.keyboard_shortcuts.capture.is_some()
                    && (compositor.desktop_interactions.active_panel()
                        != Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
                        || compositor.desktop_interactions.settings_section()
                            != aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard
                        || compositor.keyboard_settings.settings_tab != crate::render::KeyboardSettingsTab::Shortcuts)
                {
                    compositor.keyboard_shortcuts.capture = None;
                }

                // A selected shortcut row temporarily owns keyboard input.
                // Modifier keys are held until a non-modifier key completes the chord.
                if let Some(shortcut_id) = compositor.keyboard_shortcuts.capture.clone() {
                    if state == KeyState::Released {
                        if compositor.consumed_shortcut_keys.remove(&keycode) {
                            return FilterResult::Intercept(());
                        }
                        return FilterResult::Intercept(());
                    }
                    if state == KeyState::Pressed {
                        let raw = key.modified_sym().raw();
                        if raw == 0xff1b && !modifiers.ctrl && !modifiers.alt
                            && !modifiers.logo && !modifiers.shift
                        {
                            compositor.keyboard_shortcuts.capture = None;
                        } else if matches!(raw, 0xffe1 | 0xffe2 | 0xffe3 | 0xffe4 | 0xffe9 | 0xffea | 0xffeb | 0xffec) {
                            compositor.consumed_shortcut_keys.insert(keycode);
                            return FilterResult::Intercept(());
                        } else {
                            let binding = aurea_desktop_api::input::keyboard::KeyboardShortcutBinding {
                                keysym: raw,
                                modifiers: aurea_desktop_api::input::keyboard::KeyboardShortcutModifiers {
                                    super_key: modifiers.logo,
                                    ctrl: modifiers.ctrl,
                                    alt: modifiers.alt,
                                    shift: modifiers.shift,
                                },
                            };
                            match compositor.keyboard_shortcuts.settings.set_binding(&shortcut_id, binding) {
                                Ok(_) => compositor.keyboard_shortcuts.capture = None,
                                Err(aurea_desktop_api::input::keyboard::KeyboardShortcutEditError::BindingConflict) => {
                                    // Keep capture active so the user can try another chord.
                                }
                                Err(_) => compositor.keyboard_shortcuts.capture = None,
                            }
                        }
                        compositor.consumed_shortcut_keys.insert(keycode);
                        compositor.request_all_output_frames();
                    }
                    return FilterResult::Intercept(());
                }

                // The identification surface is modal: Escape cancels it
                // and is never forwarded to the focused application.
                if compositor.keyboard_settings.identification.is_some()
                    && state == KeyState::Pressed
                    && key.modified_sym().raw() == 0xff1b
                {
                    compositor.dismiss_keyboard_identification();
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                // The open clipboard-history flyout takes its navigation keys.
                if state == KeyState::Pressed
                    && compositor.handle_clipboard_flyout_key(
                        key.modified_sym().raw(),
                        !modifiers.ctrl && !modifiers.alt && !modifiers.logo,
                    )
                {
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed && key.modified_sym().raw() == 0xff7f {
                    num_lock_toggled = true;
                }
                let keysym = key.modified_sym().raw();
                let is_super_key = matches!(keysym, 0xffeb | 0xffec);

                // A standalone Super tap opens the Launcher on release. If
                // another key is pressed first, the pending tap is cancelled
                // and Super remains available as a normal chord modifier.
                if state == KeyState::Released
                    && compositor.keyboard.pending_launcher_key.as_deref() == Some(keycode_identity.as_str())
                {
                    compositor.keyboard.pending_launcher_key = None;
                    compositor.consumed_shortcut_keys.remove(&keycode);
                    let _ = compositor.handle_keyboard_shortcut(key.modified_sym(), *modifiers);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Released && compositor.consumed_shortcut_keys.remove(&keycode)
                {
                    return FilterResult::Intercept(());
                }

                // XKB_KEY_XF86EmojiPicker is the canonical XKB symbol for
                // Linux KEY_EMOJI_PICKER (evdev 0x249). Match the semantic
                // symbol, never a vendor/product identifier.
                if state == KeyState::Pressed
                    && key.modified_sym().raw() == 0x1008_1249
                    && compositor.desktop_interactions
                        .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleEmojiPicker)
                        .is_ok()
                {
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && is_super_key
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.shift
                {
                    compositor.keyboard.pending_launcher_key = Some(keycode_identity.clone());
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor.keyboard.pending_launcher_key.is_some()
                    && compositor.keyboard.pending_launcher_key.as_deref() != Some(keycode_identity.as_str())
                {
                    // Any intervening key means this is a chord, not a tap.
                    compositor.keyboard.pending_launcher_key = None;
                }

                // Media keys are reported to the Shell and never reach a client.
                if super::hardware_keys_input::is_hardware_key(key.modified_sym().raw()) {
                    if state == KeyState::Pressed {
                        compositor.handle_hardware_key(key.modified_sym().raw());
                    }
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                // An edited System Settings field owns the keyboard.
                if compositor.settings_text_field_editing() {
                    if state == KeyState::Pressed {
                        compositor.handle_settings_text_key(
                            key.modified_sym().raw(),
                            modifiers.ctrl,
                            modifiers.alt || modifiers.logo,
                        );
                    }
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if compositor.desktop_interactions.active_panel()
                    == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::EmojiPicker)
                {
                    if state == KeyState::Pressed {
                        let search = compositor.desktop_interactions.emoji_picker_search_controller();
                        let raw = key.modified_sym().raw();
                        if raw == 0xff1b {
                            // Escape follows native search-panel behavior: the first
                            // press clears a non-empty query; a second press dismisses
                            // the picker. Never close the panel while search text remains.
                            if !search.query().is_empty() {
                                search.set_query("");
                                if let Some(compose) = compositor.keyboard.emoji_compose.as_mut() {
                                    compose.reset();
                                }
                            } else {
                                if let Some(compose) = compositor.keyboard.emoji_compose.as_mut() {
                                    compose.reset();
                                }
                                let _ = compositor.desktop_interactions.send(
                                    aurea_desktop_api::desktop_interaction::DesktopInteraction::DismissActivePanel,
                                );
                            }
                        } else if modifiers.ctrl && raw == 0xff08 {
                            search.delete_previous_word();
                        } else if raw == 0xff08 {
                            search.delete_previous_grapheme();
                        } else if modifiers.ctrl && matches!(raw, 0x61 | 0x41) {
                            // Ctrl+A clears the active query; the next printable
                            // character starts a fresh search composition.
                            search.set_query("");
                            if let Some(compose) = compositor.keyboard.emoji_compose.as_mut() {
                                compose.reset();
                            }
                        } else if raw == 0xff09 || raw == 0xfe20 {
                            search.cycle_category(modifiers.shift || raw == 0xfe20);
                            if let Some(compose) = compositor.keyboard.emoji_compose.as_mut() {
                                compose.reset();
                            }
                        } else if raw == 0xff55 || raw == 0xff56 {
                            // Page Up/Down move through the full result set in
                            // twelve-cell pages; Tab remains category navigation.
                            let recents = compositor.desktop_interactions
                                .emoji_picker_recents_controller().snapshot();
                            let results = aurea_text_services::emoji::picker_page(
                                &search.query(), search.category(), &recents,
                            );
                            if !results.is_empty() {
                                let current_page = search.selected_index() / 12;
                                let target_page = if raw == 0xff55 {
                                    current_page.saturating_sub(1)
                                } else {
                                    (current_page + 1).min((results.len() - 1) / 12)
                                };
                                search.set_selected_index(target_page * 12, results.len());
                            }
                            if let Some(compose) = compositor.keyboard.emoji_compose.as_mut() {
                                compose.reset();
                            }
                        } else if matches!(raw, 0xff50 | 0xff57) {
                            // Home/End provide deterministic access to the first
                            // and last visible result without traversing the grid.
                            let recents = compositor.desktop_interactions
                                .emoji_picker_recents_controller().snapshot();
                            let results = aurea_text_services::emoji::picker_page(
                                &search.query(),
                                search.category(),
                                &recents,
                            );
                            if !results.is_empty() {
                                let index = if raw == 0xff50 { 0 } else { results.len() - 1 };
                                search.set_selected_index(index, results.len());
                            }
                        } else if matches!(raw, 0xff51..=0xff54) {
                            let recents = compositor.desktop_interactions
                                .emoji_picker_recents_controller().snapshot();
                            let results = aurea_text_services::emoji::picker_page(
                                &search.query(),
                                search.category(),
                                &recents,
                            );
                            let selected_variant_count = results
                                .get(search.selected_index())
                                .map(|entry| {
                                    aurea_text_services::emoji::variants(entry.glyph).count()
                                })
                                .unwrap_or(0);
                            if modifiers.shift
                                && matches!(raw, 0xff51 | 0xff53)
                                && selected_variant_count > 0
                            {
                                let delta = if raw == 0xff51 { -1 } else { 1 };
                                search.move_variant_selection(delta, selected_variant_count);
                            } else {
                                search.reset_variant_selection();
                                match raw {
                                    0xff51 => search.move_selection_horizontal(-1, 6, results.len()),
                                    0xff53 => search.move_selection_horizontal(1, 6, results.len()),
                                    0xff52 => search.move_selection_vertical(-1, 6, results.len()),
                                    0xff54 => search.move_selection_vertical(1, 6, results.len()),
                                    _ => {}
                                }
                            }
                        } else if raw == 0xff0d || raw == 0xff8d {
                            let recents = compositor.desktop_interactions
                                .emoji_picker_recents_controller().snapshot();
                            let results = aurea_text_services::emoji::picker_page(
                                &search.query(),
                                search.category(),
                                &recents,
                            );
                            if let Some(entry) = results.get(search.selected_index()) {
                                // Enter commits exactly the glyph currently previewed
                                // in the selected cell. Requiring a second Shift modifier
                                // here would make the visible variant selection misleading.
                                let text = aurea_text_services::emoji::variants(entry.glyph)
                                    .nth(search.selected_variant_index())
                                    .map(|variant| variant.glyph)
                                    .unwrap_or(entry.glyph)
                                    .to_owned();
                                search.set_selected_index(0, results.len());
                                search.reset_variant_selection();
                                let target = compositor.text_target_generation();
                                let _ = compositor.desktop_interactions.send(
                                    aurea_desktop_api::desktop_interaction::DesktopInteraction::CommitInputText {
                                        selection: match aurea_desktop_api::emoji::EmojiSelection::from_glyph(text) {
                                            Some(selection) => selection,
                                            None => {
                                                tracing::warn!("Emoji Picker rejected a selection outside the shared catalog");
                                                return FilterResult::Intercept(());
                                            }
                                        },
                                        target,
                                    },
                                );
                            }
                        } else if !modifiers.ctrl && !modifiers.alt && !modifiers.logo {
                            // Convert the effective XKB keysym instead of assuming
                            // ASCII. This preserves the active layout's accented
                            // letters, punctuation and other Unicode characters.
                            // Dead-key composition remains owned by the active
                            // XKB keymap and is intentionally not approximated here.
                            // Keep compose state local to the picker. Normal application
                            // text continues through the regular Wayland/XKB path.
                            let composed = compositor
                                .emoji_compose
                                .as_mut()
                                .map(|compose| compose.feed(raw));
                            let text = match composed {
                                Some(super::keyboard_compose::ComposeResult::Pending) => None,
                                Some(super::keyboard_compose::ComposeResult::Composed(text)) => Some(text),
                                Some(super::keyboard_compose::ComposeResult::Cancelled) => {
                                    keysym_to_unicode(raw).map(|character| character.to_string())
                                }
                                Some(super::keyboard_compose::ComposeResult::Unhandled) | None => {
                                    keysym_to_unicode(raw).map(|character| character.to_string())
                                }
                            };
                            if let Some(text) = text {
                                let mut query = search.query();
                                query.extend(text.chars().flat_map(char::to_lowercase));
                                if unicode_segmentation::UnicodeSegmentation::graphemes(
                                    query.as_str(), true,
                                )
                                .count()
                                    <= 64
                                {
                                    search.set_query(query);
                                }
                            }
                        }
                        compositor.consumed_shortcut_keys.insert(keycode);
                    }
                    // The picker owns keyboard input; nothing reaches the app.
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor.desktop_interactions.active_panel()
                        == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::PowerConfirmation)
                {
                    // A held confirmation key can generate repeated press events.
                    // Consume those repeats without dispatching the same semantic
                    // power action more than once for a single physical key press.
                    if compositor.consumed_shortcut_keys.contains(&keycode) {
                        return FilterResult::Intercept(());
                    }

                    use aurea_desktop_api::{
                        desktop_interaction::DesktopInteraction,
                        power::PowerRequestState,
                    };

                    let request = compositor.desktop_interactions.power_confirmation();
                    let awaiting_confirmation = request.is_some_and(|request| {
                        request.state == PowerRequestState::AwaitingConfirmation
                    });
                    let keysym = key.modified_sym().raw();
                    let interaction = if awaiting_confirmation && keysym == 0xff1b {
                        Some(DesktopInteraction::CancelPowerRequest)
                    } else if awaiting_confirmation
                        && matches!(keysym, 0xff0d | 0xff8d | 0x20)
                    {
                        Some(DesktopInteraction::ConfirmPowerRequest)
                    } else if !awaiting_confirmation && keysym == 0xff1b {
                        Some(DesktopInteraction::DismissActivePanel)
                    } else {
                        None
                    };

                    // A compositor-owned modal must never leak keyboard input
                    // to the application surface behind it. Enter/Space confirms,
                    // Escape cancels, and every other key remains consumed.
                    if let Some(interaction) = interaction
                        && compositor.desktop_interactions.send(interaction).is_err()
                    {
                        tracing::debug!("Shell power confirmation receiver is no longer available");
                    }
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if compositor.desktop_interactions.active_panel()
                    == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SnapLayouts)
                {
                    if state == KeyState::Pressed {
                        if compositor.consumed_shortcut_keys.contains(&keycode) {
                            return FilterResult::Intercept(());
                        }
                        match key.modified_sym().raw() {
                            0xff1b => {
                                let _ = compositor.desktop_interactions.send(
                                    aurea_desktop_api::desktop_interaction::DesktopInteraction::DismissActivePanel,
                                );
                                compositor.request_all_output_frames();
                            }
                            0xff0d | 0xff8d | 0x20 => {
                                compositor.apply_snap_layout_selection();
                            }
                            0xff51 => {
                                compositor.snap_layout_selected_index =
                                    if compositor.snap_layout_selected_index % 3 == 0 {
                                        compositor.snap_layout_selected_index + 2
                                    } else {
                                        compositor.snap_layout_selected_index - 1
                                    };
                                compositor.request_all_output_frames();
                            }
                            0xff53 => {
                                compositor.snap_layout_selected_index =
                                    if compositor.snap_layout_selected_index % 3 == 2 {
                                        compositor.snap_layout_selected_index - 2
                                    } else {
                                        compositor.snap_layout_selected_index + 1
                                    };
                                compositor.request_all_output_frames();
                            }
                            0xff52 => {
                                compositor.snap_layout_selected_index =
                                    compositor.snap_layout_selected_index.saturating_sub(3);
                                compositor.request_all_output_frames();
                            }
                            0xff54 => {
                                compositor.snap_layout_selected_index =
                                    (compositor.snap_layout_selected_index + 3).min(5);
                                compositor.request_all_output_frames();
                            }
                            _ => {}
                        }
                        compositor.consumed_shortcut_keys.insert(keycode);
                    }
                    // The native Snap picker owns input while visible.
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && key.modified_sym().raw() == 0xff1b
                    && compositor.desktop_interactions.context_menu_is_open()
                {
                    let _ = compositor.desktop_interactions.send(
                        aurea_desktop_api::desktop_interaction::DesktopInteraction::DismissContextMenu,
                    );
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor.handle_application_menu_key(key.modified_sym().raw())
                {
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor.consumed_shortcut_keys.contains(&keycode)
                {
                    // Ignore key-repeat events for a shortcut already consumed.
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor
                        .window_drag_preview
                        .is_some_and(|preview| preview.snap_bar.is_some())
                {
                    let keysym = key.modified_sym().raw();
                    let movement = match keysym {
                        0xff51 => Some((-1, 0)),
                        0xff53 => Some((1, 0)),
                        0xff52 => Some((0, -1)),
                        0xff54 => Some((0, 1)),
                        _ => None,
                    };
                    if let Some((horizontal, vertical)) = movement {
                        if let Some(mut preview) = compositor.window_drag_preview
                            && let Some((bar, selected)) = preview.snap_bar
                        {
                            let focused = bar.move_selection(
                                selected,
                                horizontal,
                                vertical,
                            );
                            preview = preview.with_snap_bar(bar, Some(focused));
                            compositor.window_drag_preview = Some(preview);
                            compositor.request_all_output_frames();
                        }
                        compositor.consumed_shortcut_keys.insert(keycode);
                        return FilterResult::Intercept(());
                    }
                }

                if state == KeyState::Pressed && compositor.snap_assist.is_some() {
                    let keysym = key.modified_sym().raw();
                    match keysym {
                        0xff1b => {
                            compositor.dismiss_snap_assist();
                        }
                        0xff0d | 0xff8d | 0x20 => {
                            compositor.apply_snap_assist_selection();
                        }
                        0xff51 => {
                            compositor.move_snap_assist_focus(-1, 0);
                        }
                        0xff53 => {
                            compositor.move_snap_assist_focus(1, 0);
                        }
                        0xff52 => {
                            compositor.move_snap_assist_focus(0, -1);
                        }
                        0xff54 => {
                            compositor.move_snap_assist_focus(0, 1);
                        }
                        _ => {}
                    }
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                if state == KeyState::Pressed
                    && compositor.handle_keyboard_shortcut(key.modified_sym(), *modifiers)
                {
                    compositor.consumed_shortcut_keys.insert(keycode);
                    return FilterResult::Intercept(());
                }

                FilterResult::Forward
            },
        );

        // Persist only the explicit physical Num Lock toggle, never on every
        // key event. Disk I/O stays outside the XKB filter closure.
        if num_lock_toggled {
            let enabled = keyboard.modifier_state().num_lock;
            if let Err(error) = self.keyboard.num_lock_store.set(enabled) {
                tracing::warn!(%error, "Unable to persist Num Lock preference");
            }
        }
    }

    /// Handles the focused application's shared menu-bar keyboard navigation.
    ///
    /// Alt enters the menu bar; arrows move between categories and commands,
    /// Enter/Space activate an enabled command, and Escape closes the dropdown.
    fn handle_application_menu_key(&mut self, keysym: u32) -> bool {
        use aurea_human_interfaces::{
            application_menu::ApplicationMenuBarPresentation,
            application_menu_interaction::ApplicationMenuKey, localization::Locale,
        };

        let snapshot = self.application_menus.snapshot();
        let Some(request) = snapshot.request else {
            self.application_menu_state.blur();
            return false;
        };
        let locale_tag = self
            .desktop_interactions
            .active_locale_controller()
            .snapshot();
        let presentation = ApplicationMenuBarPresentation::new(
            request.menu_bar(),
            Locale::from_language_tag(&locale_tag),
        );
        let menus = &presentation.menus;

        // Alt is the conventional Windows menu-bar access key.
        if matches!(keysym, 0xffe9 | 0xffea) {
            let index = self.application_menu_state.focused_menu().unwrap_or(0);
            let opened = self.application_menu_state.open(index, menus);
            if opened {
                self.request_all_output_frames();
            }
            return opened;
        }

        if !self.application_menu_state.is_open() {
            return false;
        }
        let key = match keysym {
            0xff1b => ApplicationMenuKey::Escape,
            0xff0d | 0xff8d => ApplicationMenuKey::Enter,
            0x20 => ApplicationMenuKey::Space,
            0xff51 => ApplicationMenuKey::ArrowLeft,
            0xff52 => ApplicationMenuKey::ArrowUp,
            0xff53 => ApplicationMenuKey::ArrowRight,
            0xff54 => ApplicationMenuKey::ArrowDown,
            _ => return false,
        };
        if let Some(command) = self.application_menu_state.handle_key(key, menus)
            && !self.application_menus.dispatch(command)
        {
            tracing::debug!(?command, "Application menu command was no longer available");
        }
        self.request_all_output_frames();
        true
    }

    /// Focuses a mapped surface only when no client currently owns keyboard focus.
    ///
    /// Mapping a new client surface is not, by itself, permission to steal
    /// focus from an already active application. A future activation-token
    /// policy can explicitly authorize focus changes initiated by user input.
    pub(crate) fn focus_surface_if_unset(&mut self, surface: WlSurface) {
        let focus_is_set = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
            .is_some();

        if !focus_is_set {
            self.focus_surface(Some(surface));
        }
    }

    /// Changes the focused Wayland surface for the compositor seat.
    pub fn focus_surface(&mut self, surface: Option<WlSurface>) {
        // Keep the native window service authoritative for focus and stacking.
        // The Wayland surface is resolved only at this adapter boundary.
        if let Some(surface_ref) = surface.as_ref() {
            if let Some(window_id) = self.window_protocols.id_for_surface(surface_ref) {
                if self.windowing.native.window(window_id).is_some()
                    && let Err(error) = self.windowing.native.focus(window_id)
                {
                    tracing::debug!(?window_id, ?error, "Native window focus was not applied");
                }
            } else {
                self.windowing.native.clear_focus();
            }
        } else {
            self.windowing.native.clear_focus();
        }

        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
    }
}
