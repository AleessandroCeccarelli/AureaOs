// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings toggles and modal pointer ownership.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_system_settings_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> bool {
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.handle_clipboard_setting_press(location)
        {
            return true;
        }
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.handle_quick_sliders_press(device, button, location)
        {
            return true;
        }
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.handle_quick_tiles_press(location)
        {
            return true;
        }
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.handle_notification_settings_press(location)
        {
            return true;
        }

        // Keyboard layout catalogue: paginated navigation and explicit selection.
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
            && self.desktop_interactions.settings_section()
                == aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard
        {
            let hit = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / (panel_width / 960.0);
                    let y = ((location.y - origin.y as f64) as f32 - top) / (panel_height / 600.0);
                    if !(326.0..944.0).contains(&x) {
                        return None;
                    }
                    if (84.0..=120.0).contains(&y) && (770.0..=944.0).contains(&x) {
                        return Some(if x < 858.0 {
                            4_000_000_usize
                        } else {
                            4_000_001_usize
                        });
                    }
                    if self.keyboard_settings.settings_tab == crate::render::KeyboardSettingsTab::Shortcuts {
                        if (146.0..=552.0).contains(&y) {
                            let row = ((y - 146.0) / 14.0).floor() as usize;
                            if x >= 922.0 {
                                return Some(5_000_000 + row * 2 + 1);
                            }
                            if x >= 902.0 {
                                return Some(5_000_000 + row * 2);
                            }
                            return Some(4_000_100 + row);
                        }
                        return (130.0..=590.0).contains(&y).then_some(4_000_002_usize);
                    }
                    let keyboards = &self.keyboard_settings.layout_settings.physical_keyboards;
                    let selected_index = keyboards
                        .iter()
                        .position(|keyboard| {
                            Some(keyboard.device)
                                == self.keyboard_settings.layout_settings.selected_physical_keyboard
                        })
                        .unwrap_or(0);
                    let inventory_page = selected_index / 3;
                    let inventory_start = inventory_page * 3;
                    if (176.0..218.0).contains(&y) && (680.0..944.0).contains(&x) {
                        let row = ((y - 176.0) / 14.0).floor() as usize;
                        let index = inventory_start + row;
                        if row < 3 && index < keyboards.len() {
                            // The geometry label is an explicit manual override control.
                            if (890.0..944.0).contains(&x) {
                                return Some(2_000_000 + index);
                            }
                            return Some(1_000_000 + index);
                        }
                    }
                    if (220.0..=240.0).contains(&y)
                        && (870.0..940.0).contains(&x)
                        && keyboards.len() > 3
                    {
                        return Some(if x < 906.0 {
                            3_000_000_usize
                        } else {
                            3_000_001_usize
                        });
                    }
                    if (244.0..=270.0).contains(&y) {
                        return Some(0_usize);
                    }
                    if (562.0..=590.0).contains(&y) && (864.0..=938.0).contains(&x) {
                        return Some(if x < 900.0 { 1_usize } else { 2_usize });
                    }
                    if self.keyboard_settings.layout_settings.search_query.is_empty()
                        && !self.keyboard_settings.layout_settings.suggestions.is_empty()
                        && (296.0..=332.0).contains(&y)
                    {
                        return Some(usize::MAX);
                    }
                    let has_suggestion = !self.keyboard_settings.layout_settings.suggestions.is_empty()
                        && self.keyboard_settings.layout_settings.search_query.is_empty();
                    let list_top = if has_suggestion { 356.0 } else { 314.0 };
                    if !(list_top..=548.0).contains(&y) {
                        return None;
                    }
                    let row = ((y - list_top) / 42.0).floor() as usize;
                    (row < 5).then_some(row + 10)
                });
            if let Some(target) = hit {
                if target == 4_000_000 || target == 4_000_001 {
                    self.keyboard_settings.settings_tab = if target == 4_000_000 {
                        self.keyboard_shortcuts.capture = None;
                        crate::render::KeyboardSettingsTab::Layout
                    } else {
                        crate::render::KeyboardSettingsTab::Shortcuts
                    };
                    self.request_all_output_frames();
                } else if target >= 5_000_000 {
                    let encoded = target - 5_000_000;
                    let index = encoded / 2;
                    let reset = encoded % 2 == 1;
                    let id = self
                        .keyboard_shortcuts.settings
                        .snapshot()
                        .shortcuts
                        .get(index)
                        .filter(|shortcut| {
                            shortcut.user_configurable && (reset || shortcut.can_disable)
                        })
                        .map(|shortcut| shortcut.id.clone());
                    if let Some(id) = id {
                        let _ = if reset {
                            self.keyboard_shortcuts.settings.reset(&id)
                        } else {
                            self.keyboard_shortcuts.settings.disable(&id)
                        };
                        self.keyboard_shortcuts.capture = None;
                        self.request_all_output_frames();
                    }
                } else if target >= 4_000_100 {
                    let index = target - 4_000_100;
                    self.keyboard_shortcuts.capture = self
                        .keyboard_shortcuts.settings
                        .snapshot()
                        .shortcuts
                        .get(index)
                        .filter(|shortcut| shortcut.user_configurable)
                        .map(|shortcut| shortcut.id.clone());
                    self.request_all_output_frames();
                } else if target == 4_000_002 {
                    // Consume clicks in the shortcut workspace without activating layout controls.
                } else if target >= 1_000_000
                    && target < 1_000_000 + self.keyboard_settings.layout_settings.physical_keyboards.len()
                {
                    let device = self
                        .keyboard_settings.layout_settings
                        .physical_keyboards
                        .get(target - 1_000_000)
                        .map(|keyboard| keyboard.device);
                    if let Some(device) = device {
                        self.select_physical_keyboard(device);
                    }
                } else if target >= 2_000_000
                    && target < 2_000_000 + self.keyboard_settings.layout_settings.physical_keyboards.len()
                {
                    let selected = self
                        .keyboard_settings.layout_settings
                        .physical_keyboards
                        .get(target - 2_000_000)
                        .map(|keyboard| (keyboard.device, keyboard.geometry));
                    if let Some((device, current)) = selected {
                        use aurea_desktop_api::input::keyboard::KeyboardGeometry;
                        let next = match current {
                            Some(KeyboardGeometry::Ansi) => KeyboardGeometry::Iso,
                            Some(KeyboardGeometry::Iso) => KeyboardGeometry::Jis,
                            Some(KeyboardGeometry::Jis)
                            | Some(KeyboardGeometry::Unknown)
                            | None => KeyboardGeometry::Ansi,
                        };
                        let _ = self.set_physical_keyboard_geometry(device, next);
                    }
                } else if target == 3_000_000 || target == 3_000_001 {
                    let count = self.keyboard_settings.layout_settings.physical_keyboards.len();
                    let selected_index = self
                        .keyboard_settings.layout_settings
                        .physical_keyboards
                        .iter()
                        .position(|keyboard| {
                            Some(keyboard.device)
                                == self.keyboard_settings.layout_settings.selected_physical_keyboard
                        })
                        .unwrap_or(0);
                    let page_count = count.div_ceil(3).max(1);
                    let current_page = selected_index / 3;
                    let next_page = if target == 3_000_000 {
                        current_page.saturating_sub(1)
                    } else {
                        (current_page + 1).min(page_count - 1)
                    };
                    if let Some(keyboard) = self
                        .keyboard_settings.layout_settings
                        .physical_keyboards
                        .get(next_page * 3)
                    {
                        self.select_physical_keyboard(keyboard.device);
                    }
                } else if target == 0 {
                    self.desktop_interactions
                        .settings_text_field_controller()
                        .begin(
                        aurea_desktop_api::desktop_interaction::SettingsField::KeyboardLayoutSearch,
                        &self.keyboard_settings.layout_settings.search_query,
                    );
                } else if target == 1 || target == 2 {
                    let layouts = self
                        .keyboard_settings.layout_settings
                        .search(&self.keyboard_settings.layout_settings.search_query)
                        .into_iter()
                        .filter(|entry| {
                            !self.keyboard_settings.layout_settings.search_query.is_empty()
                                || !self
                                    .keyboard_settings.layout_settings
                                    .suggestions
                                    .iter()
                                    .any(|item| item.layout == entry.id)
                        })
                        .count();
                    let page_count = layouts.div_ceil(5).max(1);
                    if target == 1 {
                        self.keyboard_settings.layout_settings.page =
                            self.keyboard_settings.layout_settings.page.saturating_sub(1);
                    } else {
                        self.keyboard_settings.layout_settings.page =
                            (self.keyboard_settings.layout_settings.page + 1).min(page_count - 1);
                    }
                    self.request_all_output_frames();
                } else {
                    let layout = if target == usize::MAX {
                        self.keyboard_settings.layout_settings
                            .suggestions
                            .first()
                            .map(|item| item.layout.clone())
                    } else {
                        let row = target - 10;
                        self.keyboard_settings.layout_settings
                            .search(&self.keyboard_settings.layout_settings.search_query)
                            .into_iter()
                            .filter(|entry| {
                                !self.keyboard_settings.layout_settings.search_query.is_empty()
                                    || !self
                                        .keyboard_settings.layout_settings
                                        .suggestions
                                        .iter()
                                        .any(|item| item.layout == entry.id)
                            })
                            .nth(self.keyboard_settings.layout_settings.page * 5 + row)
                            .map(|entry| entry.id)
                    };
                    if let Some(layout) = layout {
                        let already_active = self
                            .keyboard_settings.layout_settings
                            .active
                            .as_ref()
                            .is_some_and(|selection| selection.active == layout);
                        if !already_active {
                            let _ = self.select_keyboard_layout_from_settings(layout);
                        }
                    }
                }
                return true;
            }
        }

        // System Settings owns its controls. Snap is global; automatic
        // Tiling applies only to the currently selected virtual workspace.
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
            && self.desktop_interactions.settings_section()
                == aurea_desktop_api::desktop_interaction::SettingsSection::Pointing
        {
            // The four workspace tabs share the same 960x600 artwork coordinate
            // system used by every Settings hit target.
            let selected_tab = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if !(84.0..104.0).contains(&y) || !(326.0..944.0).contains(&x) {
                        return None;
                    }
                    let offset = x - 326.0;
                    let slot = (offset / 154.0).floor() as usize;
                    if slot >= 4 || offset - slot as f32 * 154.0 >= 150.0 {
                        return None;
                    }
                    Some(slot)
                });
            if let Some(tab) = selected_tab {
                self.pointing.pointing_settings_tab = match tab {
                    0 => crate::render::PointingSettingsTab::Mouse,
                    1 => crate::render::PointingSettingsTab::Touchpad,
                    2 => crate::render::PointingSettingsTab::Touchscreen,
                    _ => crate::render::PointingSettingsTab::TabletPen,
                };
                self.pointing.touchpad_speed_drag = None;
                self.request_all_output_frames();
                return true;
            }

            // Pen-tip action is a real, per-device control. The artwork uses
            // the same 256x160 logical coordinate space as the panel hit map.
            let target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    // The artwork is rendered on a 960x600 canvas. Keep hit
                    // testing in that same coordinate space so pen controls remain
                    // aligned at every output size and scale factor.
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::TabletPen {
                        return None;
                    }
                    const CONTROL_LEFTS: [f32; 4] = [470.0, 580.0, 690.0, 800.0];
                    if !(470.0..910.0).contains(&x) {
                        return None;
                    }
                    (0..3).find_map(|index| {
                        let card_top = 410.0 + index as f32 * 54.0;
                        let action_row_y = card_top + 40.0;
                        let pressure_row_y = card_top + 28.0;
                        let slot = CONTROL_LEFTS
                            .iter()
                            .position(|left| (*left..*left + 110.0).contains(&x))?;
                        if (pressure_row_y - 5.0..pressure_row_y + 5.0).contains(&y) {
                            let within_component = (x - CONTROL_LEFTS[slot]) / 110.0;
                            let direction = if within_component < 0.5 {
                                -1.0_f64
                            } else {
                                1.0_f64
                            };
                            Some((index, 4 + slot, direction))
                        } else if (action_row_y - 6.0..action_row_y + 6.0).contains(&y) {
                            Some((index, slot, 1.0_f64))
                        } else {
                            None
                        }
                    })
                });
            // Page navigation is shown only when more than four displays are enabled.
            let touchscreen_output_page_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Touchscreen
                    {
                        return None;
                    }
                    let mut outputs = self
                        .output_manager
                        .registry()
                        .iter()
                        .filter(|candidate| candidate.is_enabled())
                        .map(|candidate| candidate.id())
                        .collect::<Vec<_>>();
                    outputs.sort();
                    if outputs.len() <= 4 || !(450.0..490.0).contains(&x) {
                        return None;
                    }
                    let touchscreen_card = self
                        .pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| match self.pointing.pointing_settings_tab {
                            crate::render::PointingSettingsTab::Mouse => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                            }
                            crate::render::PointingSettingsTab::Touchpad => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                            }
                            crate::render::PointingSettingsTab::Touchscreen => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            }
                            crate::render::PointingSettingsTab::TabletPen => matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            ),
                        })
                        .enumerate()
                        .any(|(index, entry)| {
                            let card_top = 140.0 + index as f32 * 100.0;
                            entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                                && (card_top + 50.0..card_top + 56.0).contains(&y)
                        });
                    touchscreen_card.then_some(if x < 470.0 { -1_i8 } else { 1_i8 })
                });
            // Display assignment controls mirror the compact choices rendered
            // on each touchscreen card. The scene inventory contains enabled outputs only.
            let touchscreen_output_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Touchscreen
                    {
                        return None;
                    }
                    let mut choices = self
                        .output_manager
                        .registry()
                        .iter()
                        .filter(|candidate| candidate.is_enabled())
                        .map(|candidate| (candidate.id(), candidate.name().to_owned()))
                        .collect::<Vec<_>>();
                    choices.sort_by_key(|(output_id, _)| *output_id);
                    let page_start = self.pointing.touchscreen_output_page * 4;
                    let choices = choices
                        .into_iter()
                        .skip(page_start)
                        .take(4)
                        .collect::<Vec<_>>();
                    if choices.is_empty() || !(344.0..490.0).contains(&x) {
                        return None;
                    }
                    let slot_width = 146.0 / choices.len() as f32;
                    let slot = (((x - 344.0) / slot_width).floor() as usize).min(choices.len() - 1);
                    let touchscreen = self
                        .pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| match self.pointing.pointing_settings_tab {
                            crate::render::PointingSettingsTab::Mouse => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                            }
                            crate::render::PointingSettingsTab::Touchpad => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                            }
                            crate::render::PointingSettingsTab::Touchscreen => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            }
                            crate::render::PointingSettingsTab::TabletPen => matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            ),
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            (card_top + 56.0..card_top + 82.0)
                                .contains(&y)
                                .then_some(entry.id)
                        })?;
                    Some((touchscreen, choices[slot].0))
                });
            // Guided calibration action shares the touchscreen card geometry:
            // inactive = start, active = cancel, completed = confirm.
            let touchscreen_guided_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Touchscreen
                    {
                        return None;
                    }
                    if !(680.0..800.0).contains(&x) {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| {
                            entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            let card_top = 140.0 + index as f32 * 100.0;
                            (card_top + 56.0..card_top + 82.0)
                                .contains(&y)
                                .then_some(entry.id)
                        })
                });
            // A touchscreen's reset action uses the same ordered device inventory
            // and 960x600 artwork coordinates as its rendered card.
            let touchscreen_reset_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Touchscreen
                    {
                        return None;
                    }
                    if !(812.0..930.0).contains(&x) {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| match self.pointing.pointing_settings_tab {
                            crate::render::PointingSettingsTab::Mouse => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                            }
                            crate::render::PointingSettingsTab::Touchpad => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                            }
                            crate::render::PointingSettingsTab::Touchscreen => {
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            }
                            crate::render::PointingSettingsTab::TabletPen => matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            ),
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            ((card_top + 56.0..card_top + 82.0).contains(&y)).then_some(entry.id)
                        })
                });
            // Mouse acceleration and speed are edited on the owning mouse card.
            let mouse_target = self.display.output_manager.registry().iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.display.output_manager.logical_bounds(output.id()).ok().flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height = (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Mouse { return None; }
                    self.pointing_devices().devices().into_iter()
                        .filter(|entry| match self.pointing.pointing_settings_tab {
                            crate::render::PointingSettingsTab::Mouse =>
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Mouse,
                            crate::render::PointingSettingsTab::Touchpad =>
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad,
                            crate::render::PointingSettingsTab::Touchscreen =>
                                entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen,
                            crate::render::PointingSettingsTab::TabletPen => matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            ),
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Mouse {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            let acceleration_row = (card_top + 54.0..card_top + 70.0).contains(&y);
                            let scroll_row = (card_top + 30.0..card_top + 46.0).contains(&y);
                            let acceleration = entry.capabilities.supports(aurea_desktop_api::input::StandardInputCapability::PointerAcceleration);
                            let scrolling = entry.capabilities.supports(aurea_desktop_api::input::StandardInputCapability::VerticalScroll)
                                || entry.capabilities.supports(aurea_desktop_api::input::StandardInputCapability::HorizontalScroll)
                                || entry.capabilities.supports(aurea_desktop_api::input::StandardInputCapability::HighResolutionScroll);
                            if (!acceleration_row && !scroll_row) || (!acceleration && !scrolling) {
                                return None;
                            }
                            let control = if scroll_row && scrolling && (500.0..522.0).contains(&x) {
                                Some(4_u8)
                            } else if scroll_row && scrolling && (524.0..546.0).contains(&x) {
                                Some(5_u8)
                            } else if scroll_row && scrolling && (720.0..752.0).contains(&x) {
                                Some(6_u8)
                            } else if acceleration_row && acceleration && (500.0..558.0).contains(&x) {
                                Some(0_u8)
                            } else if acceleration_row && acceleration && (564.0..622.0).contains(&x) {
                                Some(1_u8)
                            } else if acceleration_row && acceleration && (735.0..759.0).contains(&x) {
                                Some(2_u8)
                            } else if acceleration_row && acceleration && (765.0..789.0).contains(&x) {
                                Some(3_u8)
                            } else if acceleration_row && acceleration && (900.0..930.0).contains(&x) {
                                Some(7_u8)
                            } else { None };
                            control.map(|control| (entry.id, control))
                        })
                });
            // Auxiliary mouse-button assignments are cycled directly on the
            // owning device card. Each detected button occupies one equal slot.
            let button_mapping_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Mouse {
                        return None;
                    }
                    if !(426.0..914.0).contains(&x) {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| {
                            entry.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Mouse {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            if !(card_top + 78.0..card_top + 94.0).contains(&y) {
                                return None;
                            }
                            let buttons = self.observed_pointer_auxiliary_buttons(entry.id);
                            if buttons.is_empty() {
                                return None;
                            }
                            let slot_width = 488.0 / buttons.len() as f32;
                            let slot = (((x - 426.0) / slot_width).floor() as usize)
                                .min(buttons.len() - 1);
                            Some((entry.id, buttons[slot]))
                        })
                });
            if let Some((device_id, physical_code)) = button_mapping_target {
                use aurea_desktop_api::input::{
                    PointerButtonAction as Action, PointerButtonMapping,
                };
                let next_action = match self.pointer_button_mapping_action(device_id, physical_code)
                {
                    Action::PassThrough => Action::Primary,
                    Action::Primary => Action::Secondary,
                    Action::Secondary => Action::Middle,
                    Action::Middle => Action::Back,
                    Action::Back => Action::Forward,
                    Action::Forward => Action::Disabled,
                    Action::Disabled => Action::PassThrough,
                };
                if let Some(mapping) = PointerButtonMapping::new(physical_code, next_action)
                    && self.set_pointer_button_mapping(device_id, mapping)
                {
                    tracing::debug!(
                        device = device_id.0,
                        physical_code,
                        ?next_action,
                        "Updated auxiliary mouse button action"
                    );
                    self.request_all_output_frames();
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some(direction) = touchscreen_output_page_target {
                let mut outputs = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .map(|output| output.id())
                    .collect::<Vec<_>>();
                outputs.sort();
                let page_count = outputs.len().div_ceil(4).max(1);
                self.pointing.touchscreen_output_page = if direction < 0 {
                    self.pointing.touchscreen_output_page.saturating_sub(1)
                } else {
                    (self.pointing.touchscreen_output_page + 1).min(page_count - 1)
                };
                self.request_all_output_frames();
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some((device_id, output_id)) = touchscreen_output_target {
                if self.assign_touchscreen_output(device_id, output_id) {
                    tracing::info!(
                        device_id = device_id.0,
                        output_id,
                        "Assigned touchscreen to display from System Settings"
                    );
                    self.request_all_output_frames();
                } else {
                    tracing::warn!(
                        device_id = device_id.0,
                        output_id,
                        "Touchscreen display assignment was rejected"
                    );
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some(device_id) = touchscreen_guided_target {
                let active = self.touchscreen_calibration_progress(device_id).is_ok();
                let candidate_ready = self
                    .preview_touchscreen_calibration(device_id)
                    .ok()
                    .flatten()
                    .is_some();
                let accepted = if candidate_ready {
                    self.confirm_touchscreen_calibration(device_id).is_ok()
                } else if active {
                    self.cancel_touchscreen_calibration(device_id)
                } else {
                    self.begin_touchscreen_calibration(device_id).is_ok()
                };
                if accepted {
                    tracing::info!(
                        device_id = device_id.0,
                        candidate_ready,
                        active,
                        "Updated guided touchscreen calibration from System Settings"
                    );
                    self.request_all_output_frames();
                } else {
                    tracing::warn!(
                        device_id = device_id.0,
                        "Guided touchscreen calibration action was rejected"
                    );
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some(device_id) = touchscreen_reset_target {
                if self.reset_touchscreen_calibration(device_id) {
                    tracing::info!(
                        device_id = device_id.0,
                        "Reset touchscreen calibration from System Settings"
                    );
                    self.request_all_output_frames();
                } else {
                    tracing::warn!(
                        device_id = device_id.0,
                        "Touchscreen calibration reset was rejected"
                    );
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some((device_id, control)) = mouse_target {
                use aurea_desktop_api::input::{
                    PointerAccelerationProfile as Accel, PointerSettings,
                };
                let current = self.pointing.pointer_settings_for(device_id);
                let profile = match control {
                    0 => Accel::Adaptive,
                    1 => Accel::Flat,
                    _ => current.profile(),
                };
                let speed = match control {
                    2 => (current.speed() - 0.1).max(-1.0),
                    3 => (current.speed() + 0.1).min(1.0),
                    _ => current.speed(),
                };
                let scroll_speed = match control {
                    4 => (current.scroll_speed() - 0.25).max(0.25),
                    5 => (current.scroll_speed() + 0.25).min(4.0),
                    _ => current.scroll_speed(),
                };
                let natural = if control == 6 {
                    !current.natural_scrolling()
                } else {
                    current.natural_scrolling()
                };
                let shake_to_locate = if control == 7 {
                    !current.shake_to_locate()
                } else {
                    current.shake_to_locate()
                };
                if let Some(updated) = PointerSettings::new(profile, speed, shake_to_locate)
                    .and_then(|settings| settings.with_scroll(scroll_speed, natural))
                    && self.set_pointer_device_settings(device_id, updated)
                {
                    tracing::debug!(
                        device = device_id.0,
                        control,
                        "Updated persisted mouse preference from System Settings"
                    );
                    self.request_all_output_frames();
                }
                return true;
            }
            // Touchpad tap-to-click is edited on its own device card.
            let touchpad_target = self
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
                    let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                    let panel_height =
                        (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let sx = panel_width / 960.0;
                    let sy = panel_height / 600.0;
                    let x = ((location.x - origin.x as f64) as f32 - left) / sx;
                    let y = ((location.y - origin.y as f64) as f32 - top) / sy;
                    if self.pointing.pointing_settings_tab != crate::render::PointingSettingsTab::Touchpad {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| {
                            entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            let row_y = y - card_top;
                            let caps = entry.capabilities.touchpad();
                            let natural_scroll =
                                (650.0..694.0).contains(&x) && (10.0..30.0).contains(&row_y);
                            let two_finger_scroll =
                                (714.0..744.0).contains(&x) && (12.0..28.0).contains(&row_y);
                            let tap_click = (850.0..894.0).contains(&x)
                                && (10.0..30.0).contains(&row_y)
                                && caps.is_some_and(|capabilities| capabilities.tap_to_click);
                            let disable_typing =
                                (650.0..694.0).contains(&x) && (32.0..52.0).contains(&row_y);
                            let edge_scroll =
                                (714.0..744.0).contains(&x) && (34.0..50.0).contains(&row_y);
                            let tap_drag =
                                (850.0..894.0).contains(&x) && (32.0..52.0).contains(&row_y);
                            let acceleration_profile = (414.0..445.0).contains(&x)
                                && (34.0..47.0).contains(&row_y)
                                && caps.is_some_and(|capabilities| {
                                    let slot = (((x - 414.0) / 11.0).floor() as usize).min(2);
                                    match slot {
                                        0 => true,
                                        1 => capabilities.adaptive_acceleration,
                                        _ => capabilities.flat_acceleration,
                                    }
                                });
                            let speed_slider = (450.0..550.0).contains(&x)
                                && (33.0..47.0).contains(&row_y)
                                && caps
                                    .is_some_and(|capabilities| capabilities.pointer_acceleration);
                            let click_method_slot = if (500.0..626.0).contains(&x) {
                                Some((((x - 500.0) / 42.0).floor() as u8).min(2))
                            } else {
                                None
                            };
                            let click_method = (56.0..72.0).contains(&row_y)
                                && click_method_slot.is_some()
                                && caps.is_some_and(|capabilities| {
                                    match click_method_slot.unwrap_or(0) {
                                        0 => true,
                                        1 => capabilities.button_areas,
                                        _ => capabilities.clickfinger,
                                    }
                                });
                            let tap_map_slot = if (500.0..592.0).contains(&x) {
                                Some((((x - 500.0) / 52.0).floor() as u8).min(1))
                            } else {
                                None
                            };
                            let tap_button_map = (76.0..92.0).contains(&row_y)
                                && tap_map_slot.is_some()
                                && caps
                                    .is_some_and(|capabilities| capabilities.max_tap_fingers > 0);
                            let tap_drag_lock = (700.0..730.0).contains(&x)
                                && (78.0..94.0).contains(&row_y)
                                && caps.is_some_and(|capabilities| {
                                    capabilities.tap_and_drag && capabilities.max_tap_fingers > 0
                                });
                            let advanced_left_handed = (810.0..840.0).contains(&x)
                                && (78.0..94.0).contains(&row_y)
                                && caps.is_some_and(|capabilities| capabilities.left_handed);
                            let advanced_middle_emulation = (910.0..940.0).contains(&x)
                                && (78.0..94.0).contains(&row_y)
                                && caps.is_some_and(|capabilities| {
                                    capabilities.middle_button_emulation
                                });
                            if natural_scroll
                                && !caps.is_some_and(|capabilities| capabilities.natural_scrolling)
                            {
                                return None;
                            }
                            if two_finger_scroll
                                && !caps.is_some_and(|capabilities| capabilities.two_finger_scroll)
                            {
                                return None;
                            }
                            if disable_typing
                                && !caps
                                    .is_some_and(|capabilities| capabilities.disable_while_typing)
                            {
                                return None;
                            }
                            if edge_scroll
                                && !caps.is_some_and(|capabilities| capabilities.edge_scrolling)
                            {
                                return None;
                            }
                            if tap_drag
                                && !caps.is_some_and(|capabilities| capabilities.tap_and_drag)
                            {
                                return None;
                            }
                            (natural_scroll
                                || two_finger_scroll
                                || tap_click
                                || disable_typing
                                || edge_scroll
                                || tap_drag
                                || acceleration_profile
                                || speed_slider
                                || click_method
                                || tap_button_map
                                || tap_drag_lock
                                || advanced_left_handed
                                || advanced_middle_emulation)
                                .then_some((
                                    entry.id,
                                    if natural_scroll {
                                        2_u8
                                    } else if disable_typing {
                                        3
                                    } else if tap_drag {
                                        1
                                    } else if two_finger_scroll {
                                        4
                                    } else if edge_scroll {
                                        5
                                    } else if acceleration_profile {
                                        9 + (((x - 414.0) / 11.0).floor() as u8).min(2)
                                    } else if speed_slider {
                                        8
                                    } else if click_method {
                                        12 + click_method_slot.unwrap_or(0)
                                    } else if tap_button_map {
                                        17 + tap_map_slot.unwrap_or(0)
                                    } else if tap_drag_lock {
                                        19
                                    } else if advanced_left_handed {
                                        15
                                    } else if advanced_middle_emulation {
                                        16
                                    } else {
                                        0
                                    },
                                ))
                        })
                });
            if let Some((device_id, control)) = touchpad_target {
                if control == 8 {
                    self.pointing.touchpad_speed_drag = Some(device_id);
                }
                let current = self.touchpad_settings_for(device_id);
                let updated = match control {
                    1 => current.with_tap_and_drag(!current.tap_and_drag()),
                    2 => current.with_natural_scrolling(!current.natural_scrolling()),
                    3 => current.with_disable_while_typing(!current.disable_while_typing()),
                    4 => current.with_two_finger_scroll(!current.two_finger_scroll()),
                    5 => current.with_edge_scrolling(!current.edge_scrolling()),
                    8 => current,
                    9 => current.with_acceleration_profile(
                        aurea_desktop_api::input::TouchpadAccelerationProfile::DeviceDefault,
                    ),
                    10 => current.with_acceleration_profile(
                        aurea_desktop_api::input::TouchpadAccelerationProfile::Adaptive,
                    ),
                    11 => current.with_acceleration_profile(
                        aurea_desktop_api::input::TouchpadAccelerationProfile::Flat,
                    ),
                    12 => current.with_click_method(
                        aurea_desktop_api::input::TouchpadClickMethod::DeviceDefault,
                    ),
                    13 => current.with_click_method(
                        aurea_desktop_api::input::TouchpadClickMethod::ButtonAreas,
                    ),
                    14 => current.with_click_method(
                        aurea_desktop_api::input::TouchpadClickMethod::Clickfinger,
                    ),
                    15 => current.with_left_handed(!current.left_handed()),
                    16 => current.with_middle_button_emulation(!current.middle_button_emulation()),
                    17 => current.with_tap_button_map(
                        aurea_desktop_api::input::TouchpadTapButtonMap::LeftRightMiddle,
                    ),
                    18 => current.with_tap_button_map(
                        aurea_desktop_api::input::TouchpadTapButtonMap::LeftMiddleRight,
                    ),
                    19 => current.with_tap_drag_lock(!current.tap_drag_lock()),
                    _ => current.with_tap_to_click(!current.tap_to_click()),
                };
                if self.set_touchpad_device_settings(device_id, updated) {
                    tracing::debug!(
                        device = device_id.0,
                        control,
                        "Updated touchpad preference from System Settings"
                    );
                    self.request_all_output_frames();
                }
            }
            if let Some((index, slot, direction)) = target {
                use aurea_desktop_api::input::{
                    InputDeviceKind, PenButtonAction, PenPressureCurve, PenSettings,
                    StandardInputCapability as Capability,
                };
                let mut tablets = self
                    .pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|entry| entry.kind == InputDeviceKind::Tablet)
                    .collect::<Vec<_>>();
                tablets.sort_by_key(|entry| entry.id.0);
                if let Some(tablet) = tablets.get(index)
                    && let Some(profile) = self.pointer_manager.pen_settings(tablet.id)
                {
                    let supports = |capability| tablet.capabilities.supports(capability);
                    // Keep the settings cycle limited to actions that the
                    // compositor can actually execute for desktop-owned pen input.
                    // Middle-click and editing shortcuts are intentionally excluded:
                    // they need a focused-application routing contract, not a global
                    // synthetic pointer or keyboard event.
                    let cycle_click = |current| match current {
                        PenButtonAction::PrimaryClick => PenButtonAction::SecondaryClick,
                        PenButtonAction::SecondaryClick => PenButtonAction::Disabled,
                        _ => PenButtonAction::PrimaryClick,
                    };
                    let (pressure_curve, tip, barrel_1, barrel_2, eraser) = match slot {
                        0 => (
                            profile.pressure_curve(),
                            cycle_click(profile.tip_action()),
                            profile.barrel_button_1(),
                            profile.barrel_button_2(),
                            profile.eraser_action(),
                        ),
                        1 if supports(Capability::PenButtons) => (
                            profile.pressure_curve(),
                            profile.tip_action(),
                            cycle_click(profile.barrel_button_1()),
                            profile.barrel_button_2(),
                            profile.eraser_action(),
                        ),
                        2 if supports(Capability::PenButtons) => (
                            profile.pressure_curve(),
                            profile.tip_action(),
                            profile.barrel_button_1(),
                            cycle_click(profile.barrel_button_2()),
                            profile.eraser_action(),
                        ),
                        3 if supports(Capability::PenEraser) => (
                            profile.pressure_curve(),
                            profile.tip_action(),
                            profile.barrel_button_1(),
                            profile.barrel_button_2(),
                            cycle_click(profile.eraser_action()),
                        ),
                        4..=7 if supports(Capability::PenPressure) => {
                            let (mut c1, mut c2) = profile.pressure_curve().control_points();
                            let component = slot - 4;
                            let original = match component {
                                0 => c1[0],
                                1 => c1[1],
                                2 => c2[0],
                                _ => c2[1],
                            };
                            let mut candidate = profile.pressure_curve();
                            for step in 1..=20 {
                                let value =
                                    (original + direction * step as f64 * 0.05).clamp(0.0, 1.0);
                                match component {
                                    0 => c1[0] = value,
                                    1 => c1[1] = value,
                                    2 => c2[0] = value,
                                    _ => c2[1] = value,
                                }
                                if let Ok(curve) = PenPressureCurve::new(c1, c2) {
                                    candidate = curve;
                                    break;
                                }
                            }
                            (
                                candidate,
                                profile.tip_action(),
                                profile.barrel_button_1(),
                                profile.barrel_button_2(),
                                profile.eraser_action(),
                            )
                        }
                        _ => (
                            profile.pressure_curve(),
                            profile.tip_action(),
                            profile.barrel_button_1(),
                            profile.barrel_button_2(),
                            profile.eraser_action(),
                        ),
                    };
                    if slot == 0
                        || (slot == 1 || slot == 2) && supports(Capability::PenButtons)
                        || slot == 3 && supports(Capability::PenEraser)
                        || (4..=7).contains(&slot) && supports(Capability::PenPressure)
                    {
                        let updated =
                            PenSettings::new(pressure_curve, tip, barrel_1, barrel_2, eraser);
                        if self.pointer_manager.set_pen_settings(tablet.id, updated) {
                            tracing::debug!(
                                device = tablet.id.0,
                                slot,
                                "Updated pen control from System Settings"
                            );
                            self.request_all_output_frames();
                        }
                    }
                }
            }
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            return true;
        }

        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
        {
            if button == BTN_LEFT {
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
                        let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                        let panel_height =
                            (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                        let left = (size.width as f32 - panel_width) / 2.0;
                        let top = (size.height as f32 - panel_height) / 2.0;
                        let sx = panel_width / 256.0;
                        let sy = panel_height / 160.0;
                        let x = (location.x - origin.x as f64) as f32 - left;
                        let y = (location.y - origin.y as f64) as f32 - top;
                        if (168.0 * sx..230.0 * sx).contains(&x)
                            && (58.0 * sy..82.0 * sy).contains(&y)
                        {
                            Some(0_u8)
                        } else if (168.0 * sx..230.0 * sx).contains(&x)
                            && (88.0 * sy..112.0 * sy).contains(&y)
                        {
                            Some(1_u8)
                        } else {
                            None
                        }
                    });
                if let Some(control) = control {
                    let controller = self.windowing.tiling_settings.window_management();
                    let mut preferences = controller.snapshot();
                    if control == 0 {
                        preferences.snap_enabled = !preferences.snap_enabled;
                    } else {
                        let workspace = self.windowing.window_manager.active_workspace();
                        preferences.automatic_tiling_enabled[workspace] =
                            !preferences.automatic_tiling_enabled[workspace];
                    }
                    controller.set_snap_enabled(preferences.snap_enabled);
                    for (workspace, enabled) in preferences
                        .automatic_tiling_enabled
                        .iter()
                        .copied()
                        .enumerate()
                    {
                        let _ = controller.set_automatic_tiling_enabled(workspace, enabled);
                    }
                    if let Err(error) = self.windowing.window_management_store.set(preferences) {
                        tracing::warn!(%error, "Could not persist window-management preferences");
                    }
                    self.request_all_output_frames();
                }
            }
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            return true;
        }
        false
    }
}
