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
    backend::input::ButtonState,
    input::pointer::{ButtonEvent, Focus, GrabStartData},
    reexports::wayland_server::Resource,
    utils::SERIAL_COUNTER,
};

use super::AureaCompositor;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

fn is_desktop_context_button(button: u32) -> bool {
    matches!(button, BTN_LEFT | BTN_RIGHT)
}

// BTN_SIDE/BTN_EXTRA and BTN_FORWARD/BTN_BACK are intentionally not
// intercepted by desktop chrome: they are delivered unchanged to Wayland clients.

mod context_menu;
mod emoji_picker;
mod permission_consent;
mod power_confirmation;
mod releases;
mod snap_layouts;
mod system_settings;
mod window_preview;

impl AureaCompositor {
    /// Sends a physical button event and focuses/raises the clicked toplevel.
    pub fn handle_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        time: u32,
    ) {
        let seat_transition =
            self.pointer_manager
                .update_button(device, button, state == ButtonState::Pressed);
        if state == ButtonState::Released
            && button == BTN_LEFT
            && self.clipboard_scrollbar_drag == Some(device)
        {
            self.clipboard_scrollbar_drag = None;
            self.desktop_panel_consumed_buttons.remove(&(device, button));
            return;
        }
        if state == ButtonState::Released
            && self
                .desktop_panel_consumed_buttons
                .remove(&(device, button))
        {
            return;
        }
        if !seat_transition {
            return;
        }

        // Hit testing uses stable logical window coordinates while the incoming
        // scene is temporarily translated for presentation. Consume desktop
        // clicks during the 200 ms motion so a visible window cannot be clicked
        // at a different, pre-transition position.
        if self.workspace_transition_progress().is_some() && is_desktop_context_button(button) {
            if state == ButtonState::Pressed {
                self.desktop_panel_consumed_buttons.insert((device, button));
            }
            return;
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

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

        // Clipboard history is a lightweight compositor-owned panel.
        // Its header close affordance and outside-click dismissal both close
        // the panel; clicking the Dock badge toggles it independently.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && matches!(
                self.desktop_interactions.active_panel(),
                Some(
                    aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory
                        | aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistoryClearConfirmation
                )
            )
        {
            let location = pointer.current_location();
            let panel_hit = self
                .output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    // Keep hit-testing geometry identical to the artwork layout
                    // in artwork/panels.rs: the history surface is 42% wide,
                    // while its destructive-confirmation surface is shorter.
                    let panel_width = (size.width as f32 * 0.42).clamp(1.0, 560.0);
                    let (height_ratio, width_ratio) =
                        if self.desktop_interactions.active_panel()
                            == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistoryClearConfirmation)
                        {
                            (36.0, 42.0)
                        } else {
                            (58.0, 42.0)
                        };
                    let panel_height =
                        (panel_width * height_ratio / width_ratio)
                            .min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let x = (location.x - origin.x as f64) as f32;
                    let y = (location.y - origin.y as f64) as f32;
                    if !(x >= left && x < left + panel_width && y >= top && y < top + panel_height) {
                        return None;
                    }
                    let artwork_x = (x - left) / panel_width * 256.0;
                    let artwork_y = (y - top) / panel_height * 160.0;
                    Some((
                        (216.0..238.0).contains(&artwork_x)
                            && (22.0..42.0).contains(&artwork_y),
                        artwork_x,
                        artwork_y,
                    ))
                });
            if button == BTN_LEFT && panel_hit.is_some_and(|(close, _, _)| close) {
                let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
            } else if button == BTN_LEFT
                && self.desktop_interactions.active_panel()
                    == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory)
                && panel_hit.is_some_and(|(_, x, y)| {
                    (174.0..210.0).contains(&x) && (22.0..42.0).contains(&y)
                })
            {
                let _ = self.desktop_interactions.send(DesktopInteraction::ConfirmClearClipboardHistory);
            } else if panel_hit.is_none() {
                let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
                // Consume the dismissing click. In particular, a click on the
                // Dock badge must not dismiss and immediately reopen the panel
                // through normal Dock hit testing in the same event.
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            } else {
                if button == BTN_LEFT
                    && self.desktop_interactions.active_panel()
                        == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistoryClearConfirmation)
                    && let Some((_, artwork_x, artwork_y)) = panel_hit
                {
                    if (24.0..124.0).contains(&artwork_x)
                        && (112.0..138.0).contains(&artwork_y)
                    {
                        let _ = self.desktop_interactions.send(DesktopInteraction::ClearClipboardHistory);
                    } else if (132.0..232.0).contains(&artwork_x)
                        && (112.0..138.0).contains(&artwork_y)
                    {
                        let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
                    }
                }
                if button == BTN_LEFT
                    && self.desktop_interactions.active_panel()
                        == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory)
                    && let Some((_, artwork_x, artwork_y)) = panel_hit
                    && (238.0..248.0).contains(&artwork_x)
                    && (74.0..146.0).contains(&artwork_y)
                {
                    self.clipboard_scrollbar_drag = Some(device);
                    const TRACK_TOP: f32 = 74.0;
                    const TRACK_HEIGHT: f32 = 72.0;
                    let snapshot = self.desktop_interactions.clipboard_history();
                    let maximum_offset = snapshot.entries.len().saturating_sub(
                        aurea_desktop_api::desktop_interaction::CLIPBOARD_HISTORY_VISIBLE_ROWS,
                    );
                    let fraction = ((artwork_y - TRACK_TOP) / TRACK_HEIGHT).clamp(0.0, 1.0);
                    let target = (fraction * maximum_offset as f32).round() as usize;
                    let _ = self.desktop_interactions.set_clipboard_history_scroll_offset(target);
                } else if button == BTN_LEFT
                    && self.desktop_interactions.active_panel()
                        == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory)
                    && let Some((_, _, artwork_y)) = panel_hit
                {
                    const FIRST_ROW_TOP: f32 = 74.0;
                    const ROW_HEIGHT: f32 = 9.0;
                    if (FIRST_ROW_TOP..74.0 + 8.0 * ROW_HEIGHT).contains(&artwork_y) {
                        let visible_index = ((artwork_y - FIRST_ROW_TOP) / ROW_HEIGHT) as usize;
                        let snapshot = self.desktop_interactions.clipboard_history();
                        let index = snapshot.scroll_offset.saturating_add(visible_index);
                        if let Some(entry) = snapshot.entries.get(index) {
                            let mime_type = entry
                                .mime_types
                                .iter()
                                .find(|mime| mime.starts_with("text/plain"))
                                .or_else(|| entry.mime_types.first());
                            if let Some(mime_type) = mime_type {
                                let _ = self.desktop_interactions.send(
                                    DesktopInteraction::RestoreClipboardHistory {
                                        entry_id: entry.id,
                                        mime_type: mime_type.clone(),
                                    },
                                );
                            }
                        }
                    }
                }
                // The panel surface owns clicks even where no control exists.
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            }
            if panel_hit.is_some_and(|(hit, _, _)| hit) {
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            }
            self.request_all_output_frames();
        }

        // Snap Assist owns primary/secondary pointer input while its offer
        // is visible. A zone click changes destination; a window click commits.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.snap_assist.is_some()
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
            self.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        // Desktop menus own only primary/secondary clicks. Auxiliary mouse
        // buttons (including browser back/forward) must always reach clients.
        if state == ButtonState::Pressed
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
                self.desktop_panel_consumed_buttons.insert((device, button));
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
            pointer.current_location(),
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
        if state == ButtonState::Pressed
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
                self.window_manager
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
                self.window_manager.raise_toplevel(&surface);
                self.focus_surface(Some(surface));
            }
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        if state == ButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
            if let Some((surface, action)) = self.window_manager.caption_action_at(location) {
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
                self.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
        }

        if state == ButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
            if let Some((group_id, surface)) = self.window_manager.tab_at_location(location) {
                self.activate_tiling_tab(group_id, &surface);
                self.desktop_panel_consumed_buttons.insert((device, button));
                return;
            }
        }

        if state == ButtonState::Pressed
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
            self.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
            return;
        }

        if state == ButtonState::Pressed && button == BTN_LEFT {
            let location = pointer.current_location();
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
                            let panel_width = (logical_width * 0.50).min(1280.0);
                            let panel_height = (logical_height * 0.65).min(720.0);
                            let panel_x = (presentation.launcher_mark.x
                                + presentation.launcher_mark.width * 0.68)
                                .min((logical_width - 32.0).max(0.0));
                            let panel_y =
                                (presentation.launcher_mark.y + 12.0 - panel_height).max(16.0);
                            let panel_width =
                                panel_width.min((logical_width - panel_x - 16.0).max(0.0));
                            let panel_height = panel_height
                                .min((presentation.launcher_mark.y + 12.0 - panel_y).max(0.0));
                            let scale_factor =
                                0.94 + 0.06 * launcher_presentation.progress.clamp(0.0, 1.0);
                            let animated_width = panel_width * scale_factor;
                            let animated_height = panel_height * scale_factor;
                            let animated_y = panel_y + panel_height - animated_height;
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
                        self.desktop_panel_consumed_buttons.insert((device, button));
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
                    let hit = self.output_manager.registry().iter()
                        .filter(|output| output.is_enabled())
                        .find_map(|output| {
                            let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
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
                        self.desktop_panel_consumed_buttons.insert((device, button));
                        self.request_all_output_frames();
                        return;
                    }
                }

                // The Clipboard badge occupies its own slot immediately
                // left of the unified System Area hit target. The Shell decides
                // whether history is non-empty before showing the panel.
                let clipboard_history_hit = self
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
                        let mut presentation =
                            style.presentation((size.width as f32, size.height as f32), true)?;
                        // Geometry is stable even while the badge is absent;
                        // Shell rejects the action when the retained list is empty.
                        presentation.clipboard_history_count = 1;
                        let badge = presentation.clipboard_history_badge_rect()?;
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        badge.contains(local_pointer).then_some(())
                    })
                    .is_some();
                if clipboard_history_hit {
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::OpenClipboardHistory)
                        .is_err()
                    {
                        tracing::debug!("Shell clipboard history receiver is no longer available");
                    }
                    self.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                // Fixed System Area targets navigate into the single
                // System Settings window. They never open service mini-panels.
                let settings_section = self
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
                        [
                            aurea_desktop_api::desktop::DockSystemControl::Volume,
                            aurea_desktop_api::desktop::DockSystemControl::Network,
                            aurea_desktop_api::desktop::DockSystemControl::Bluetooth,
                            aurea_desktop_api::desktop::DockSystemControl::Clock,
                        ]
                        .into_iter()
                        .find(|control| {
                            presentation
                                .system_control_hit_rect(*control)
                                .contains(local_pointer)
                        })
                        .map(|control| control.settings_section())
                    });
                if let Some(section) = settings_section {
                    if self
                        .desktop_interactions
                        .open_settings_section(section)
                        .is_err()
                    {
                        tracing::debug!("Shell System Settings receiver is no longer available");
                    }
                    self.desktop_panel_consumed_buttons.insert((device, button));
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
                let terminal_running_index = running_app_ids
                    .iter()
                    .position(|app_id| app_id.to_ascii_lowercase().contains("terminal"));
                let terminal_running_window = running_windows
                    .iter()
                    .filter(|window| window.app_id.to_ascii_lowercase().contains("terminal"))
                    .find(|window| window.focused)
                    .or_else(|| {
                        running_windows
                            .iter()
                            .find(|window| window.app_id.to_ascii_lowercase().contains("terminal"))
                    })
                    .map(|window| window.window_id);
                let running_terminal_hit = terminal_running_index
                    .zip(terminal_running_window)
                    .and_then(|(index, window_id)| {
                        self.output_manager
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
                                let presentation = style
                                    .presentation((size.width as f32, size.height as f32), true)?;
                                let icon = presentation.running_application_icon_rect(
                                    index,
                                    running_app_ids.len(),
                                    0.0,
                                )?;
                                let local_pointer = (
                                    (location.x - origin.x as f64) as f32,
                                    (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                                );
                                icon.contains(local_pointer).then_some(window_id)
                            })
                    });
                if let Some(window_id) = running_terminal_hit {
                    // Consume the Dock target even if the window closed between
                    // the snapshot and activation; never leak the click to a
                    // different surface underneath the icon.
                    let _ = self.activate_dock_window(window_id);
                    self.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                let terminal_hit = self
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
                        let icon = presentation.terminal_icon_rect();
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        icon.contains(local_pointer).then_some(())
                    })
                    .is_some();
                if terminal_hit {
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::LaunchTerminal)
                        .is_err()
                    {
                        tracing::debug!("Shell application-launch receiver is no longer available");
                    }
                    self.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }

                let launcher_hit = self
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
                        let presentation =
                            style.presentation((size.width as f32, size.height as f32), true)?;
                        // Match the artwork's animated vertical offset so
                        // the visible Launcher mark and its input target never drift.
                        let local_pointer = (
                            (location.x - origin.x as f64) as f32,
                            (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                        );
                        presentation
                            .launcher_mark
                            .contains(local_pointer)
                            .then_some(())
                    })
                    .is_some();
                if launcher_hit {
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::ToggleLauncher)
                        .is_err()
                    {
                        tracing::debug!(
                            "Shell launcher interaction receiver is no longer available"
                        );
                    }
                    self.desktop_panel_consumed_buttons.insert((device, button));
                    self.request_all_output_frames();
                    return;
                }
            }
        }

        if state == ButtonState::Pressed && matches!(button, BTN_LEFT | BTN_RIGHT) {
            let location = pointer.current_location();
            let focused_toplevel = {
                let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
                scene
                    .surface_under(location)
                    .map(|(_, _, toplevel)| toplevel.wl_surface().clone())
            };

            match (button, focused_toplevel) {
                (BTN_LEFT, Some(surface)) => {
                    self.desktop_click_tracker.reset();
                    self.window_manager.raise_toplevel(&surface);
                    self.focus_surface(Some(surface));
                    self.request_all_output_frames();
                }
                (BTN_LEFT, None) => {
                    // The desktop canvas owns selection only when no mapped
                    // Wayland surface is under the pointer.
                    self.select_desktop_item_at(location, true);
                }
                (BTN_RIGHT, Some(_)) => {
                    // A window owns its own context-menu interaction. Do not
                    // replace it with the desktop shell menu.
                    self.desktop_click_tracker.reset();
                }
                (BTN_RIGHT, None) => {
                    // Right-click selects the item under the pointer (or
                    // clears selection on empty space) before opening the
                    // desktop-owned context menu.
                    self.select_desktop_item_at(location, false);
                    let position = DesktopPosition {
                        x: location.x.round() as i32,
                        y: location.y.round() as i32,
                    };
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::ShowContextMenu { position })
                        .is_err()
                    {
                        tracing::debug!("Shell context-menu receiver is no longer available");
                    }
                }
                _ => {}
            }
        }

        let serial = SERIAL_COUNTER.next_serial();

        // A primary press on the manual layout's divider belongs to the
        // compositor resize grab, not to the window underneath the gap.
        if state == ButtonState::Pressed && button == BTN_LEFT && !pointer.is_grabbed() {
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
        if state == ButtonState::Pressed && button == BTN_LEFT && !pointer.is_grabbed() {
            let location = pointer.current_location();
            if let Some(surface) = self.window_manager.caption_drag_surface_at(location) {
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
        if state == ButtonState::Pressed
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
                state,
            },
        );
        pointer.frame(self);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/pointer_button_tests.rs"]
mod tests;
