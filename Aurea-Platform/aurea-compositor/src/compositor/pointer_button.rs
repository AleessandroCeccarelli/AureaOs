// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer button delivery and click-to-focus policy.

use aurea_desktop_api::{
    desktop::{
        DesktopContextMenuLayout, DesktopPoint, DesktopRect, DesktopWindowPreviewInput,
        DesktopWindowPreviewLayout,
    },
    desktop_interaction::{DesktopInteraction, DesktopPosition, PowerAction},
    input::{InputDeviceId, InputDeviceProvider},
};
use smithay::{
    backend::input::ButtonState as WaylandButtonState,
    input::pointer::{ButtonEvent, Focus, GrabStartData},
    reexports::wayland_server::Resource,
    utils::SERIAL_COUNTER,
};

use super::AureaCompositor;

/// AureaOS-owned physical pointer-button transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AureaPointerButtonState {
    Pressed,
    Released,
}

impl From<AureaPointerButtonState> for WaylandButtonState {
    fn from(state: AureaPointerButtonState) -> Self {
        match state {
            AureaPointerButtonState::Pressed => Self::Pressed,
            AureaPointerButtonState::Released => Self::Released,
        }
    }
}


const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

fn is_desktop_context_button(button: u32) -> bool {
    matches!(button, BTN_LEFT | BTN_RIGHT)
}

// BTN_SIDE/BTN_EXTRA and BTN_FORWARD/BTN_BACK are intentionally not
// intercepted by desktop chrome: they are delivered unchanged to Wayland clients.

mod clipboard_setting;
mod context_menu;
mod emoji_picker;
mod notification_settings;
mod permission_consent;
mod power_confirmation;
mod quick_sliders;
mod quick_tiles;
mod releases;
mod snap_layouts;
mod system_settings;
mod window_preview;

impl AureaCompositor {
    /// Sends a physical button event and focuses/raises the clicked toplevel.
    pub fn handle_pointer_button(
        &mut self,
        device: InputDeviceId,
        physical_button: u32,
        button: u32,
        state: AureaPointerButtonState,
        time: u32,
    ) {
        let seat_transition = self.pointer_manager.update_physical_button(
            device,
            physical_button,
            button,
            state == AureaPointerButtonState::Pressed,
        );
        if state == AureaPointerButtonState::Released
            && self
                .desktop_panel_consumed_buttons
                .remove(&(device, button))
        {
            if button == BTN_LEFT && self.pointing.touchpad_speed_drag.is_some() {
                self.pointing.touchpad_speed_drag = None;
            }
            if button == BTN_LEFT {
                self.end_quick_slider_drag();
            }
            return;
        }
        if !seat_transition {
            return;
        }

        // Hit testing uses stable logical window coordinates while the incoming
        // scene is temporarily translated for presentation. Consume desktop
        // clicks during the 200 ms motion so a visible window cannot be clicked
        // at a different, pre-transition position.
        if self.windowing.workspace_transition_progress().is_some() && is_desktop_context_button(button) {
            if state == AureaPointerButtonState::Pressed {
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            }
            return;
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        // Guided keyboard identification owns pointer input while visible.
        // Both the title-bar X and the explicit Cancel action dismiss it; clicks
        // elsewhere are contained by the modal instead of reaching applications.
        if self.keyboard_settings.identification.is_some()
            && state == AureaPointerButtonState::Pressed
            && is_desktop_context_button(button)
        {
            let location = pointer.current_location();
            let mut inside_dialog = false;
            let mut dismiss = false;
            let mut choose_manually = false;
            for output in self
                .output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
            {
                let Some(bounds) = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()
                else {
                    continue;
                };
                let origin = bounds.origin();
                let size = bounds.size();
                let local_x = location.x - origin.x as f64;
                let local_y = location.y - origin.y as f64;
                if local_x < 0.0
                    || local_y < 0.0
                    || local_x >= f64::from(size.width)
                    || local_y >= f64::from(size.height)
                {
                    continue;
                }
                let Some(layout) = aurea_desktop_api::input::keyboard::KeyboardIdentificationDialogLayout::for_output(
                    size.width as f32, size.height as f32,
                ) else {
                    continue;
                };
                let contains =
                    |rect: aurea_desktop_api::input::keyboard::KeyboardIdentificationRect| {
                        local_x >= f64::from(rect.x)
                            && local_y >= f64::from(rect.y)
                            && local_x < f64::from(rect.x + rect.width)
                            && local_y < f64::from(rect.y + rect.height)
                    };
                inside_dialog = contains(layout.dialog);
                choose_manually = contains(layout.manual_action);
                dismiss = contains(layout.close_action)
                    || contains(layout.cancel_action)
                    || !inside_dialog
                    || choose_manually;
                break;
            }
            if dismiss {
                self.dismiss_keyboard_identification();
                if choose_manually {
                    let _ = self.desktop_interactions.send(
                        aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                            section: aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard,
                        },
                    );
                }
            }
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            return;
        }

        // System notifications are the top-most pointer target after the cursor.
        if state == AureaPointerButtonState::Pressed {
            let location = pointer.current_location();
            let shell_location = super::pointer_location::PointerLocation::new(location.x, location.y);
            if self.handle_notification_center_press(shell_location, button == BTN_LEFT) {
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
            if self.handle_notification_toast_press(shell_location, button == BTN_LEFT) {
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
        }

        // The Emoji Picker is a compositor-owned transient surface. Keep pointer
        // input inside its bounds and dismiss it on outside clicks without leaving
        // an invisible input grab over the desktop.

        if self.handle_emoji_picker_pointer_button(
            device,
            button,
            state,
            pointer.current_location(),
        ) {
            return;
        }

        // Snap Assist owns primary/secondary pointer input while its offer
        // is visible. A zone click changes destination; a window click commits.
        if state == AureaPointerButtonState::Pressed
            && is_desktop_context_button(button)
            && self.windowing.snap_assist.is_some()
        {
            let location = pointer.current_location();
            if button == BTN_LEFT {
                // A click outside every offered zone/window closes the chooser
                // instead of leaving an invisible input grab over the desktop.
                if !self.select_snap_assist_at(location.x.round() as i32, location.y.round() as i32)
                {
                    self.dismiss_snap_assist();
                }
            } else {
                self.dismiss_snap_assist();
            }
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        // Desktop menus own only primary/secondary clicks. Auxiliary mouse
        // buttons (including browser back/forward) must always reach clients.
        if state == AureaPointerButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.context_menu_is_open()
        {
            let location = pointer.current_location();
            let logical = DesktopPoint::new(location.x.round() as i32, location.y.round() as i32);
            let menu_layout = self
                .desktop_interactions
                .context_menu_position()
                .and_then(|anchor| self.context_menu_layout(anchor));

            if let Some(layout) = menu_layout.filter(|layout| layout.contains(logical)) {
                let interaction = if button == BTN_LEFT {
                    layout
                        .command_at(logical)
                        .map(|command| DesktopInteraction::ContextMenuCommandSelected { command })
                } else {
                    None
                };
                let interaction = interaction.unwrap_or(DesktopInteraction::DismissContextMenu);
                if self.desktop_interactions.send(interaction).is_err() {
                    tracing::debug!("Shell context-menu receiver is no longer available");
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            }

            // A click outside the menu dismisses it, then continues through
            // normal Wayland/desktop routing. A secondary click on empty
            // desktop can therefore open a new menu at the new anchor.
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissContextMenu);
        }

        if self.handle_permission_consent_pointer_button(
            device,
            button,
            state,
            pointer.current_location(),
        ) {
            return;
        }

        if self.handle_power_confirmation_pointer_button(
            device,
            button,
            state,
            pointer.current_location(),
        ) {
            return;
        }

        if self.handle_system_settings_pointer_button(
            device,
            button,
            state,
            {
                let location = pointer.current_location();
                super::pointer_location::PointerLocation::new(location.x, location.y)
            },
        ) {
            return;
        }

        if self.handle_snap_layouts_pointer_button(
            device,
            button,
            state,
            pointer.current_location(),
        ) {
            return;
        }

        // Overview and App Exposé own pointer presses. A primary click on a
        // real preview activates that mapped toplevel; every other click
        // dismisses the panel without leaking through to an application.
        if state == AureaPointerButtonState::Pressed
            && is_desktop_context_button(button)
            && matches!(
                self.desktop_interactions.active_panel(),
                Some(
                    aurea_desktop_api::desktop_interaction::DesktopPanelKind::Overview
                        | aurea_desktop_api::desktop_interaction::DesktopPanelKind::AppExpose
                )
            )
        {
            let location = pointer.current_location();
            let preview_surface = self.window_preview_surface_at(location);
            let snap_group_id = preview_surface.as_ref().and_then(|surface| {
                self.windowing.window_manager
                    .active_snap_groups()
                    .find(|group| group.members().iter().any(|(member, _)| member == surface))
                    .map(|group| group.id)
            });

            if button == BTN_LEFT
                && let Some(surface) = preview_surface
            {
                // Selecting any member of a completed Snap group from
                // Overview/App Exposé restores the whole arrangement
                // before focusing the chosen application window.
                if let Some(group_id) = snap_group_id {
                    self.restore_snap_group(group_id);
                }
                self.windowing.window_manager.raise_toplevel(&surface);
                self.focus_surface(Some(surface));
            }
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        if state == AureaPointerButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
            if let Some((surface, action)) = self.windowing.window_manager.caption_action_at(location) {
                match action {
                    crate::window_manager::CaptionAction::Minimize => {
                        self.minimize_window(&surface);
                    }
                    crate::window_manager::CaptionAction::ToggleMaximize => {
                        self.toggle_window_maximized(&surface);
                    }
                    crate::window_manager::CaptionAction::Close => {
                        self.close_window(&surface);
                    }
                }
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
        }

        if state == AureaPointerButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
            if let Some((group_id, surface)) = self.windowing.window_manager.tab_at_location(location) {
                self.activate_tiling_tab(group_id, &surface);
                self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
        }

        if state == AureaPointerButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
            && self.desktop_interactions.settings_section()
                == aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices
            && self
                .desktop_interactions
                .secret_input_controller()
                .is_active()
        {
            let location = pointer.current_location();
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
                    let width = (size.width.saturating_mul(88) / 100).clamp(1, 1280);
                    let height =
                        (width.saturating_mul(82) / 88).min(size.height.saturating_sub(32).max(1));
                    let left = (size.width - width) / 2;
                    let top = (size.height - height) / 2;
                    let px = (location.x - origin.x as f64) as f32;
                    let py = (location.y - origin.y as f64) as f32;
                    if px < left as f32
                        || px >= (left + width) as f32
                        || py < top as f32
                        || py >= (top + height) as f32
                    {
                        return None;
                    }
                    let x = (px - left as f32) * 960.0 / width as f32;
                    let y = (py - top as f32) * 600.0 / height as f32;
                    Some((x, y))
                });
            let controller = self.desktop_interactions.secret_input_controller();
            if let Some((x, y)) = target {
                if button == BTN_LEFT
                    && (492.0..=518.0).contains(&y)
                    && (700.0..=790.0).contains(&x)
                {
                    let _ = controller.submit();
                } else if button == BTN_LEFT
                    && (492.0..=518.0).contains(&y)
                    && (800.0..=890.0).contains(&x)
                {
                    controller.cancel();
                }
            }
            // A pending system credential prompt is modal: pointer clicks never
            // reach the application underneath, including clicks outside Settings.
            self.pointing.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        if state == AureaPointerButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
            // Re-evaluate edge/hover reveal on the press itself. Pointer motion
            // normally updates this state, but a click can arrive before the
            // next motion sample (notably on touchpads and at the screen edge).
            // Reveal first so the same physical click can activate the Dock
            // target instead of being consumed by a stale hidden-state snapshot.
            self.update_dock_reveal(location);
            let style = self.dock_presentation.style();
            // The Launcher mark remains interactive in AutoHide mode, but only
            // while the Dock's current transition says it is actually visible.
            // This prevents clicks on an invisible hit target and avoids
            // disabling the Launcher entirely when the Dock is revealed.
            let dock_motion = self
                .dock_presentation
                .dock_presentation(std::time::Instant::now());
            if dock_motion.visible {
                let launcher_presentation = self
                    .dock_presentation
                    .launcher_presentation(std::time::Instant::now());
                if launcher_presentation.visible {
                    if self.handle_clipboard_flyout_press(
                        super::pointer_location::PointerLocation::new(location.x, location.y),
                        launcher_presentation.progress,
                    )
                    {
                        self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                        return;
                    }
                    let power_action = self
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
                            let presentation = style
                                .presentation((size.width as f32, size.height as f32), true)?;
                            let logical_width = size.width as f32;
                            let logical_height = size.height as f32;
                            let animated_panel = presentation.launcher_panel_rect_at_progress(
                                (logical_width, logical_height),
                                launcher_presentation.progress,
                            )?;
                            let scale_factor =
                                0.94 + 0.06 * launcher_presentation.progress.clamp(0.0, 1.0);
                            let animated_width = animated_panel.width;
                            let animated_height = animated_panel.height;
                            let panel_x = animated_panel.x;
                            let animated_y = animated_panel.y;
                            let button_size = 84.0_f32 * scale_factor;
                            let button_gap = 10.0_f32 * scale_factor;
                            let button_padding = 24.0_f32 * scale_factor;
                            let row_width = button_size * 3.0 + button_gap * 2.0;
                            let row_x = panel_x + animated_width - row_width - button_padding;
                            let button_y =
                                animated_y + animated_height - button_size - button_padding;
                            let local_x = (location.x - origin.x as f64) as f32;
                            let local_y = (location.y - origin.y as f64) as f32;
                            if local_y < button_y
                                || local_y >= button_y + button_size
                                || local_x < row_x
                                || local_x >= row_x + row_width
                            {
                                return None;
                            }
                            let index = ((local_x - row_x) / (button_size + button_gap)).floor();
                            match index as u8 {
                                0 if local_x < row_x + button_size => Some(PowerAction::Shutdown),
                                1 if local_x < row_x + 2.0 * button_size + button_gap => {
                                    Some(PowerAction::Restart)
                                }
                                2 => Some(PowerAction::Suspend),
                                _ => None,
                            }
                        });
                    if let Some(action) = power_action {
                        if self
                            .desktop_interactions
                            .send(DesktopInteraction::PowerActionRequested { action })
                            .is_err()
                        {
                            tracing::debug!("Shell power-action receiver is no longer available");
                        }
                        self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                        self.request_all_output_frames();
                        return;
                    }
                }
                // Native Bluetooth Settings actions use the same centered
                // panel geometry as artwork. Device actions are explicit and
                // never infer trust from successful pairing.
                if self.desktop_interactions.active_panel()
                    == Some(
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings,
                    )
                    && self.desktop_interactions.settings_section()
                        == aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices
                {
                    let bluetooth = self
                        .desktop_interactions
                        .bluetooth_settings_controller()
                        .snapshot();
                    let hit = self.display.output_manager.registry().iter()
                        .filter(|output| output.is_enabled())
                        .find_map(|output| {
                            let bounds = self.display.output_manager.logical_bounds(output.id()).ok().flatten()?;
                            let origin = bounds.origin();
                            let size = bounds.size();
                            let width = (size.width.saturating_mul(88) / 100).clamp(1, 1280);
                            let height = (width.saturating_mul(82) / 88).min(size.height.saturating_sub(32).max(1));
                            let left = (size.width - width) / 2;
                            let top = (size.height - height) / 2;
                            let px = (location.x - origin.x as f64) as f32;
                            let py = (location.y - origin.y as f64) as f32;
                            if px < left as f32 || px >= (left + width) as f32
                                || py < top as f32 || py >= (top + height) as f32 {
                                return None;
                            }
                            let x = (px - left as f32) * 960.0 / width as f32;
                            let y = (py - top as f32) * 600.0 / height as f32;
                            let mut visible_device_rows = Vec::new();
                            for (index, peer) in bluetooth.devices.iter().filter(|peer| peer.paired).take(2).enumerate() {
                                visible_device_rows.push((peer, 256.0 + index as f32 * 34.0));
                            }
                            let paired_count = visible_device_rows.len();
                            let nearby_header_y = if paired_count == 0 { 280.0 } else { 256.0 + paired_count as f32 * 34.0 };
                            for (index, peer) in bluetooth.devices.iter().filter(|peer| !peer.paired).take(2).enumerate() {
                                visible_device_rows.push((peer, nearby_header_y + 22.0 + index as f32 * 34.0));
                            }
                            if (124.0..=150.0).contains(&y) && (800.0..=910.0).contains(&x) {
                                bluetooth.adapters.first().map(|adapter| {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::SetAdapterPowered {
                                        adapter_id: adapter.id.clone(),
                                        powered: !adapter.powered,
                                    }
                                })
                            } else if (154.0..=182.0).contains(&y) && (800.0..=910.0).contains(&x) {
                                bluetooth.adapters.first().map(|adapter| {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::SetAdapterDiscoverable {
                                        adapter_id: adapter.id.clone(),
                                        discoverable: !adapter.discoverable,
                                    }
                                })
                            } else if (188.0..=216.0).contains(&y) && (800.0..=910.0).contains(&x) {
                                bluetooth.adapters.first().map(|adapter| {
                                    if adapter.discovering {
                                        aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::StopDiscovery {
                                            adapter_id: adapter.id.clone(),
                                        }
                                    } else {
                                        aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::StartDiscovery {
                                            adapter_id: adapter.id.clone(),
                                        }
                                    }
                                })
                            } else if (492.0..=518.0).contains(&y) {
                                bluetooth.pending_pairings.first().and_then(|(request_id, _, prompt)| {
                                    match prompt {
                                        aurea_desktop_api::desktop_interaction::BluetoothPairingPresentationKind::ConfirmPasskey { .. }
                                        | aurea_desktop_api::desktop_interaction::BluetoothPairingPresentationKind::AuthorizePairing
                                        | aurea_desktop_api::desktop_interaction::BluetoothPairingPresentationKind::AuthorizeService { .. } => {
                                            if (700.0..=790.0).contains(&x) {
                                                Some(aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::AcceptPairing { request_id: *request_id })
                                            } else if (800.0..=890.0).contains(&x) {
                                                Some(aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::RejectPairing { request_id: *request_id })
                                            } else { None }
                                        }
                                        _ => None,
                                    }
                                })
                            } else if let Some((peer, _)) = visible_device_rows.iter().find(|(_, baseline)| {
                                (*baseline - 13.0..=*baseline + 8.0).contains(&y) && (735.0..=825.0).contains(&x)
                            }) {
                                Some(if peer.connected {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::DisconnectDevice { device_id: peer.id.clone() }
                                } else if peer.paired {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::ConnectDevice { device_id: peer.id.clone() }
                                } else {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::PairDevice { device_id: peer.id.clone() }
                                })
                            } else if let Some((peer, _)) = visible_device_rows.iter().find(|(peer, baseline)| {
                                peer.paired && (*baseline + 8.0..=*baseline + 22.0).contains(&y)
                                    && (340.0..=724.0).contains(&x)
                            }) {
                                let profile_index = ((x - 340.0) / 128.0).floor() as usize;
                                peer.service_uuids.get(profile_index).map(|service_uuid| {
                                    let current = peer.service_access.iter()
                                        .find(|(uuid, _)| uuid.eq_ignore_ascii_case(service_uuid))
                                        .map(|(_, access)| *access)
                                        .unwrap_or_default();
                                    let access = match current {
                                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Ask =>
                                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Allow,
                                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Allow =>
                                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Block,
                                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Block =>
                                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Ask,
                                    };
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::SetServiceAccess {
                                        device_id: peer.id.clone(),
                                        service_uuid: service_uuid.clone(),
                                        access,
                                    }
                                })
                            } else if let Some((peer, _)) = visible_device_rows.iter().find(|(peer, baseline)| {
                                peer.paired && (*baseline - 13.0..=*baseline + 8.0).contains(&y) && (830.0..=870.0).contains(&x)
                            }) {
                                Some(aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::SetDeviceTrusted {
                                    device_id: peer.id.clone(),
                                    trusted: !peer.trusted,
                                })
                            } else if let Some((peer, _)) = visible_device_rows.iter().find(|(peer, baseline)| {
                                peer.paired && (*baseline - 13.0..=*baseline + 8.0).contains(&y) && (875.0..=915.0).contains(&x)
                            }) {
                                let adapter_path = peer.id.rsplit_once('/').map(|(parent, _)| parent)?;
                                bluetooth.adapters.iter().find(|adapter| adapter.id == adapter_path).map(|adapter| {
                                    aurea_desktop_api::desktop_interaction::BluetoothSettingsAction::RemoveDevice {
                                        adapter_id: adapter.id.clone(),
                                        device_id: peer.id.clone(),
                                    }
                                })
                            } else { None }
                        });
                    if let Some(action) = hit {
                        if self.desktop_interactions.send(
                            aurea_desktop_api::desktop_interaction::DesktopInteraction::BluetoothSettingsAction(action)
                        ).is_err() {
                            tracing::debug!("Shell Bluetooth Settings receiver is no longer available");
                        }
                        self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                        self.request_all_output_frames();
                        return;
                    }
                }

                // The three status glyphs form one interactive System Controls
                // container. A click anywhere inside it toggles the shared
                // Quick Settings panel; the clock remains a separate Settings link.
                let quick_settings_hit = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .find_map(|output| {
                        if !dock_motion.visible {
                            return None;
                        }
                        let bounds = self
                            .output_manager
                            .logical_bounds(output.id())
                            .ok()
                            .flatten()?;
                        let origin = bounds.origin();
                        let size = bounds.size();
                        let presentation =
                            style.presentation((size.width as f32, size.height as f32), true)?;
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        presentation
                            .system_controls_container_rect()
                            .contains(local_pointer)
                            .then_some(())
                    });
                if quick_settings_hit.is_some() {
                    let _ = self
                        .desktop_interactions
                        .send(DesktopInteraction::ToggleDockQuickSettings);
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                // The digital clock remains an independent entry into Date & Time.
                let clock_hit = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .find_map(|output| {
                        if !dock_motion.visible {
                            return None;
                        }
                        let bounds = self
                            .output_manager
                            .logical_bounds(output.id())
                            .ok()
                            .flatten()?;
                        let origin = bounds.origin();
                        let size = bounds.size();
                        let presentation =
                            style.presentation((size.width as f32, size.height as f32), true)?;
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        Some(
                            presentation
                                .system_control_hit_rect(
                                    aurea_desktop_api::desktop::DockSystemControl::Clock,
                                )
                                .contains(local_pointer),
                        )
                    });
                if clock_hit.is_some() {
                    if self
                        .desktop_interactions
                        .open_settings_section(
                            aurea_desktop_api::desktop_interaction::SettingsSection::General,
                        )
                        .is_err()
                    {
                        tracing::debug!("Shell Date & Time receiver is no longer available");
                    }
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                // A preview card is a first-class Dock target: one primary
                // click activates that exact window and dismisses the preview.
                if let Some(window_id) = self.dock_preview_window_at(location) {
                    let _ = self.activate_dock_window(window_id);
                    self.dock_previews.publish(None);
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                // Running application entries live in the center zone and
                // activate an existing compositor-owned window. They are
                // deliberately separate from the pinned Quick Launch action.
                let running_windows = self.dock_windows.snapshot();
                let mut running_app_ids = Vec::<String>::new();
                for window in &running_windows {
                    if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                        running_app_ids.push(window.app_id.clone());
                    }
                }
                let running_target = running_windows
                    .iter()
                    .filter(|window| !window.app_id.is_empty())
                    .fold(Vec::<(String, u64, bool)>::new(), |mut entries, window| {
                        if let Some((_, _, focused)) = entries
                            .iter_mut()
                            .find(|(app_id, _, _)| app_id == &window.app_id)
                        {
                            *focused |= window.focused;
                        } else {
                            entries.push((window.app_id.clone(), window.window_id, window.focused));
                        }
                        entries
                    });
                let running_hit =
                    running_target
                        .iter()
                        .enumerate()
                        .find_map(|(index, (_, window_id, _))| {
                            self.display.output_manager
                                .registry()
                                .iter()
                                .filter(|output| output.is_enabled())
                                .find_map(|output| {
                                    if !dock_motion.visible {
                                        return None;
                                    }
                                    let bounds = self
                                        .output_manager
                                        .logical_bounds(output.id())
                                        .ok()
                                        .flatten()?;
                                    let origin = bounds.origin();
                                    let size = bounds.size();
                                    let presentation = style.presentation(
                                        (size.width as f32, size.height as f32),
                                        true,
                                    )?;
                                    let icon = presentation.running_application_icon_rect(
                                        index,
                                        running_target.len(),
                                        self.dock_presentation.running_apps_scroll_offset(),
                                    )?;
                                    let local_pointer = (
                                        (location.x - origin.x as f64) as f32,
                                        (location.y - origin.y as f64) as f32
                                            - dock_motion.offset_y,
                                    );
                                    icon.contains(local_pointer).then_some(*window_id)
                                })
                        });
                if let Some(window_id) = running_hit {
                    let _ = self.activate_dock_window(window_id);
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                let quick_launch_hit = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .find_map(|output| {
                        if !dock_motion.visible {
                            return None;
                        }
                        let bounds = self
                            .output_manager
                            .logical_bounds(output.id())
                            .ok()
                            .flatten()?;
                        let origin = bounds.origin();
                        let size = bounds.size();
                        let presentation =
                            style.presentation((size.width as f32, size.height as f32), true)?;
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        (0..presentation.quick_launch_count).find_map(|index| {
                            presentation
                                .quick_launch_icon_hit_rect_for_drop(
                                    index,
                                    presentation.quick_launch_count,
                                    None,
                                    0.0,
                                )
                                .filter(|hit| hit.contains(local_pointer))
                                .map(|_| index)
                        })
                    });
                if let Some(index) = quick_launch_hit {
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::LaunchQuickLaunchEntry { index })
                        .is_err()
                    {
                        tracing::debug!("Shell application-launch receiver is no longer available");
                    }
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                if self.activate_launcher_at(location) {
                    self.pointing.desktop_panel_consumed_buttons.insert((device, button));
                    return;
                }
            }
        }

        if state == AureaPointerButtonState::Pressed && matches!(button, BTN_LEFT | BTN_RIGHT) {
            let location = pointer.current_location();
            let focused_toplevel = {
                let scene = crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
                scene
                    .surface_under(location)
                    .map(|(_, _, toplevel)| toplevel.wl_surface().clone())
            };

            match (button, focused_toplevel) {
                (BTN_LEFT, Some(surface)) => {
                    self.desktop_click_tracker.reset();
                    self.windowing.window_manager.raise_toplevel(&surface);
                    self.focus_surface(Some(surface));
                    self.request_all_output_frames();
                }
                (BTN_LEFT, None) => {
                    // The desktop canvas owns selection only when no mapped
                    // Wayland surface is under the pointer.
                    self.route_desktop_primary_activation(location);
                }
                (BTN_RIGHT, Some(_)) => {
                    // A window owns its own context-menu interaction. Do not
                    // replace it with the desktop shell menu.
                    self.desktop_click_tracker.reset();
                }
                (BTN_RIGHT, None) => {
                    self.route_desktop_canvas_action(
                        location,
                        super::desktop_activation::DesktopCanvasAction::ContextMenu,
                    );
                }
                _ => {}
            }
        }

        let serial = SERIAL_COUNTER.next_serial();

        // A primary press on the manual layout's divider belongs to the
        // compositor resize grab, not to the window underneath the gap.
        if state == AureaPointerButtonState::Pressed && button == BTN_LEFT && !pointer.is_grabbed() {
            let start_data = GrabStartData {
                focus: pointer
                    .current_focus()
                    .map(|surface| (surface, pointer.current_location())),
                button,
                location: pointer.current_location(),
            };
            let grab = super::window_move_grab::WindowMoveGrab::new_tiling_resize(self, start_data);
            if grab.is_tiling_resize() {
                pointer.set_grab(self, grab, serial, Focus::Keep);
            }
        }

        // Dragging the title bar moves a window without requiring Alt.
        // Caption controls have already been intercepted above.
        if state == AureaPointerButtonState::Pressed && button == BTN_LEFT && !pointer.is_grabbed() {
            let location = pointer.current_location();
            if let Some(surface) = self.windowing.window_manager.caption_drag_surface_at(location) {
                let start_data = GrabStartData {
                    focus: pointer
                        .current_focus()
                        .map(|surface| (surface, pointer.current_location())),
                    button,
                    location,
                };
                let grab = super::window_move_grab::WindowMoveGrab::new_caption_move(
                    self, start_data, surface,
                );
                if grab.is_window_move() {
                    pointer.set_grab(self, grab, serial, Focus::Keep);
                }
            }
        }

        // Keep Alt+left as an additional compositor-wide move shortcut.
        // Popup grabs, client DnD, resize grabs and all other active grabs
        // remain untouched.
        if state == AureaPointerButtonState::Pressed
            && button == BTN_LEFT
            && !pointer.is_grabbed()
            && self
                .seat
                .get_keyboard()
                .is_some_and(|keyboard| keyboard.modifier_state().alt)
        {
            let start_data = GrabStartData {
                focus: pointer
                    .current_focus()
                    .map(|surface| (surface, pointer.current_location())),
                button,
                location: pointer.current_location(),
            };
            let grab = super::window_move_grab::WindowMoveGrab::new(self, start_data);
            if grab.is_window_move() {
                pointer.set_grab(self, grab, serial, Focus::Keep);
            }
        }

        pointer.button(
            self,
            &ButtonEvent {
                serial,
                time,
                button,
                state: state.into(),
            },
        );
        pointer.frame(self);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/pointer_button_tests.rs"]
mod tests;
