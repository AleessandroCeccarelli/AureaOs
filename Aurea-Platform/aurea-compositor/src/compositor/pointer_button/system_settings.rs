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
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        if state == ButtonState::Pressed
            && button == BTN_LEFT
            && self.handle_clipboard_setting_press(location)
        {
            return true;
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
            // Mouse acceleration and speed are edited on the owning mouse card.
            let mouse_target = self.output_manager.registry().iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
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
                    self.pointing_devices().devices().into_iter()
                        .filter(|entry| matches!(
                            entry.kind,
                            aurea_desktop_api::input::InputDeviceKind::Mouse
                                | aurea_desktop_api::input::InputDeviceKind::Touchpad
                                | aurea_desktop_api::input::InputDeviceKind::Touchscreen
                                | aurea_desktop_api::input::InputDeviceKind::Tablet
                                | aurea_desktop_api::input::InputDeviceKind::TabletPad
                        ))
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
                    if !(426.0..914.0).contains(&x) {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| {
                            matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Mouse
                                    | aurea_desktop_api::input::InputDeviceKind::Touchpad
                                    | aurea_desktop_api::input::InputDeviceKind::Touchscreen
                                    | aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            )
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
                self.desktop_panel_consumed_buttons.insert((device, button));
                return true;
            }
            if let Some((device_id, control)) = mouse_target {
                use aurea_desktop_api::input::{
                    PointerAccelerationProfile as Accel, PointerSettings,
                };
                let current = self.pointer_settings_for(device_id);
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
                if let Some(updated) =
                    PointerSettings::new(profile, speed, current.shake_to_locate())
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
            // Gesture controls use the same 960x600 artwork coordinates as Settings.
            let gesture_target = self.output_manager.registry().iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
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
                    self.pointing_devices().devices().into_iter()
                        .filter(|entry| matches!(entry.kind,
                            aurea_desktop_api::input::InputDeviceKind::Mouse
                            | aurea_desktop_api::input::InputDeviceKind::Touchpad
                            | aurea_desktop_api::input::InputDeviceKind::Touchscreen
                            | aurea_desktop_api::input::InputDeviceKind::Tablet
                            | aurea_desktop_api::input::InputDeviceKind::TabletPad))
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad { return None; }
                            let card_top = 140.0 + index as f32 * 100.0;
                            if !(card_top + 76.0..card_top + 94.0).contains(&y) { return None; }
                            let gesture_slots = [
                                (390.0_f32, 78.0_f32),
                                (575.0, 70.0),
                                (697.0, 52.0),
                                (797.0, 54.0),
                                (884.0, 48.0),
                            ];
                            let slot = gesture_slots
                                .iter()
                                .position(|(left, width)| (*left..*left + *width).contains(&x))?;
                            Some((entry.id, slot))
                        })
                });
            if let Some((device_id, slot)) = gesture_target {
                if let Some(mut profile) = self.touchpad_gesture_profile(device_id) {
                    match slot {
                        0 => {
                            let mut next = profile.workspace_swipe_fingers % 5 + 1;
                            if next == profile.application_swipe_fingers { next = next % 5 + 1; }
                            profile.workspace_swipe_fingers = next;
                        }
                        1 => profile.overview_swipe_fingers = profile.overview_swipe_fingers % 5 + 1,
                        2 => {
                            let mut next = profile.application_swipe_fingers % 5 + 1;
                            if next == profile.workspace_swipe_fingers { next = next % 5 + 1; }
                            profile.application_swipe_fingers = next;
                        }
                        3 => profile.horizontal_threshold = if profile.horizontal_threshold >= 500.0 { 4.0 } else { (profile.horizontal_threshold + 8.0).min(500.0) },
                        _ => profile.vertical_threshold = if profile.vertical_threshold >= 500.0 { 4.0 } else { (profile.vertical_threshold + 8.0).min(500.0) },
                    }
                    if self.set_touchpad_gesture_profile(device_id, profile) {
                        tracing::debug!(device = device_id.0, slot, "Updated touchpad gesture profile from System Settings");
                        self.request_all_output_frames();
                    }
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
                    let sx = panel_width / 256.0;
                    let sy = panel_height / 160.0;
                    let x = (location.x - origin.x as f64) as f32 - left;
                    let y = (location.y - origin.y as f64) as f32 - top;
                    if !((100.0 * sx..130.0 * sx).contains(&x)
                        || (130.0 * sx..180.0 * sx).contains(&x)
                        || (180.0 * sx..210.0 * sx).contains(&x)
                        || (210.0 * sx..252.0 * sx).contains(&x))
                    {
                        return None;
                    }
                    self.pointing_devices()
                        .devices()
                        .into_iter()
                        .filter(|entry| {
                            matches!(
                                entry.kind,
                                aurea_desktop_api::input::InputDeviceKind::Mouse
                                    | aurea_desktop_api::input::InputDeviceKind::Touchpad
                                    | aurea_desktop_api::input::InputDeviceKind::Touchscreen
                                    | aurea_desktop_api::input::InputDeviceKind::Tablet
                                    | aurea_desktop_api::input::InputDeviceKind::TabletPad
                            )
                        })
                        .enumerate()
                        .find_map(|(index, entry)| {
                            if entry.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
                                return None;
                            }
                            let card_top = 140.0 + index as f32 * 100.0;
                            let first_row =
                                (card_top + 8.0) * sy <= y && y < (card_top + 30.0) * sy;
                            let second_row =
                                (card_top + 30.0) * sy <= y && y < (card_top + 52.0) * sy;
                            let natural_scroll = first_row && (130.0 * sx..180.0 * sx).contains(&x);
                            let two_finger_scroll =
                                first_row && (180.0 * sx..210.0 * sx).contains(&x);
                            let caps = entry.capabilities.touchpad();
                            let tap_click = first_row
                                && (210.0 * sx..252.0 * sx).contains(&x)
                                && caps.is_some_and(|capabilities| capabilities.tap_to_click);
                            let disable_typing =
                                second_row && (155.0 * sx..180.0 * sx).contains(&x);
                            let edge_scroll = second_row && (180.0 * sx..210.0 * sx).contains(&x);
                            let tap_drag = second_row && (210.0 * sx..252.0 * sx).contains(&x);
                            let acceleration_slot =
                                (((x / sx - 103.5) / 2.75).floor() as usize).min(2);
                            let acceleration_profile = second_row
                                && (103.5 * sx..111.75 * sx).contains(&x)
                                && caps.is_some_and(|capabilities| match acceleration_slot {
                                    0 => capabilities.pointer_acceleration,
                                    1 => capabilities.adaptive_acceleration,
                                    _ => capabilities.flat_acceleration,
                                });
                            let speed_slider = second_row && (119.0 * sx..148.0 * sx).contains(&x);
                            let click_method_row =
                                (card_top + 50.0) * sy <= y && y < (card_top + 74.0) * sy;
                            let click_method_slot = if (125.0 * sx..156.0 * sx).contains(&x) {
                                Some((((x / sx - 125.0) / 10.5).floor() as u8).min(2))
                            } else {
                                None
                            };
                            let click_method = click_method_row
                                && click_method_slot.is_some()
                                && caps.is_some_and(|capabilities| {
                                    match click_method_slot.unwrap_or(0) {
                                        0 => true,
                                        1 => capabilities.button_areas,
                                        _ => capabilities.clickfinger,
                                    }
                                });
                            let advanced_row =
                                (card_top + 76.0) * sy <= y && y < (card_top + 96.0) * sy;
                            let tap_map_slot = if (125.0 * sx..152.5 * sx).contains(&x) {
                                Some(if x / sx < 137.5 { 0 } else { 1 })
                            } else {
                                None
                            };
                            let tap_button_map = advanced_row
                                && tap_map_slot.is_some()
                                && caps
                                    .is_some_and(|capabilities| capabilities.max_tap_fingers > 0);
                            let tap_drag_lock = advanced_row
                                && (172.0 * sx..185.0 * sx).contains(&x)
                                && caps.is_some_and(|capabilities| {
                                    capabilities.tap_and_drag && capabilities.max_tap_fingers > 0
                                });
                            let advanced_left_handed = advanced_row
                                && (200.0 * sx..212.0 * sx).contains(&x)
                                && caps.is_some_and(|capabilities| capabilities.left_handed);
                            let advanced_middle_emulation = advanced_row
                                && (227.5 * sx..235.0 * sx).contains(&x)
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
                            if speed_slider
                                && !caps
                                    .is_some_and(|capabilities| capabilities.pointer_acceleration)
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
                                        9 + (((x / sx - 103.5) / 2.75).floor() as u8).min(2)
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
                    self.touchpad_speed_drag = Some(device_id);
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
                    && let Some(profile) = self.pen_settings(tablet.id)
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
                        if self.set_pen_settings(tablet.id, updated) {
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
            self.desktop_panel_consumed_buttons.insert((device, button));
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
                    let controller = self.tiling_settings.window_management();
                    let mut preferences = controller.snapshot();
                    if control == 0 {
                        preferences.snap_enabled = !preferences.snap_enabled;
                    } else {
                        let workspace = self.window_manager.active_workspace();
                        preferences.automatic_tiling_enabled[workspace] =
                            !preferences.automatic_tiling_enabled[workspace];
                    }
                    controller.set_snap_enabled(preferences.snap_enabled);
                    for (workspace, enabled) in
                        preferences.automatic_tiling_enabled.into_iter().enumerate()
                    {
                        let _ = controller.set_automatic_tiling_enabled(workspace, enabled);
                    }
                    if let Err(error) = self.window_management_store.set(preferences) {
                        tracing::warn!(%error, "Could not persist window-management preferences");
                    }
                    self.request_all_output_frames();
                }
            }
            self.desktop_panel_consumed_buttons.insert((device, button));
            return true;
        }
        false
    }
}
