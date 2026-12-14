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
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::EmojiPicker)
        {
            let location = pointer.current_location();
            let panel_hit = self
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
                    let panel_width = (size.width as f32 * 0.58).clamp(1.0, 720.0);
                    let panel_height =
                        (panel_width * 54.0 / 58.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let x = (location.x - origin.x as f64) as f32;
                    let y = (location.y - origin.y as f64) as f32;
                    if !(x >= left && x < left + panel_width && y >= top && y < top + panel_height)
                    {
                        return None;
                    }

                    // The artwork snapshot uses a 256x160 logical design grid:
                    // six columns, two rows, with 36x28 spacing.
                    let artwork_x = (x - left) / panel_width * 256.0;
                    let artwork_y = (y - top) / panel_height * 160.0;
                    let search = self.desktop_interactions.emoji_picker_search_controller();
                    let clear_search = button == BTN_LEFT
                        && !search.query().is_empty()
                        && (216.0..238.0).contains(&artwork_x)
                        && (44.0..70.0).contains(&artwork_y);
                    let category_direction = if button == BTN_LEFT
                        && (76.0..100.0).contains(&artwork_y)
                        && (18.0..40.0).contains(&artwork_x)
                    {
                        Some(true)
                    } else if button == BTN_LEFT
                        && (76.0..100.0).contains(&artwork_y)
                        && (216.0..238.0).contains(&artwork_x)
                    {
                        Some(false)
                    } else {
                        None
                    };
                    // Match the visible selection rectangles exactly, leaving
                    // the gutters between emoji cells inert.
                    let grid_column = (0..6).find(|column| {
                        let cell_left = 23.0 + *column as f32 * 36.0;
                        (cell_left..cell_left + 32.0).contains(&artwork_x)
                    });
                    let grid_row = (0..2).find(|row| {
                        let cell_top = 98.0 + *row as f32 * 28.0;
                        (cell_top..cell_top + 23.0).contains(&artwork_y)
                    });
                    let selected = if let (true, Some(column), Some(row)) =
                        (is_desktop_context_button(button), grid_column, grid_row)
                    {
                        let recents = self
                            .desktop_interactions
                            .emoji_picker_recents_controller()
                            .snapshot();
                        let results = aurea_text_services::emoji::picker_page(
                            &search.query(),
                            search.category(),
                            &recents,
                        );
                        let index = (search.selected_index() / 12) * 12 + row * 6 + column;
                        if search.selected_index() != index {
                            search.set_selected_index(index, results.len());
                        }
                        if let Some(entry) = results.get(index) {
                            if button == BTN_RIGHT {
                                let variant_count =
                                    aurea_text_services::emoji::variants(entry.glyph).count();
                                search.move_variant_selection(1, variant_count);
                                None
                            } else {
                                Some(
                                    aurea_text_services::emoji::variants(entry.glyph)
                                        .nth(search.selected_variant_index())
                                        .map(|variant| variant.glyph)
                                        .unwrap_or(entry.glyph)
                                        .to_owned(),
                                )
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    Some((selected, category_direction, clear_search))
                });

            if let Some((selected_text, category_direction, clear_search)) = panel_hit {
                // The panel owns all pointer input inside its bounds. Arrow
                // controls and emoji cells are the only active mouse targets.
                if clear_search {
                    self.desktop_interactions
                        .emoji_picker_search_controller()
                        .set_query("");
                    // Clearing the field also discards any pending dead-key
                    // composition so the next typed character starts cleanly.
                    if let Some(compose) = self.emoji_compose.as_mut() {
                        compose.reset();
                    }
                }
                if let Some(backwards) = category_direction {
                    self.desktop_interactions
                        .emoji_picker_search_controller()
                        .cycle_category(backwards);
                    if let Some(compose) = self.emoji_compose.as_mut() {
                        compose.reset();
                    }
                }
                if button == BTN_LEFT
                    && let Some(text) = selected_text
                {
                    let target = self.text_target_generation();
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::CommitInputText {
                            selection: match aurea_desktop_api::emoji::EmojiSelection::from_glyph(text) {
                                Some(selection) => selection,
                                None => {
                                    tracing::warn!("Emoji Picker rejected a selection outside the shared catalog");
                                    self.desktop_panel_consumed_buttons.insert((device, button));
                                    self.request_all_output_frames();
                                    return;
                                }
                            },
                            target,
                        })
                        .is_err()
                    {
                        tracing::debug!("Shell text insertion receiver is no longer available");
                    }
                }
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            }

            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.request_all_output_frames();
            // Continue normal routing so the outside click still reaches its target.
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
                    let panel_width = (size.width as f32 * 0.58).clamp(1.0, 720.0);
                    let panel_height =
                        (panel_width * 54.0 / 58.0).min((size.height as f32 - 32.0).max(1.0));
                    let left = (size.width as f32 - panel_width) / 2.0;
                    let top = (size.height as f32 - panel_height) / 2.0;
                    let x = (location.x - origin.x as f64) as f32;
                    let y = (location.y - origin.y as f64) as f32;
                    if !(x >= left && x < left + panel_width && y >= top && y < top + panel_height) {
                        return None;
                    }
                    let artwork_x = (x - left) / panel_width * 256.0;
                    let artwork_y = (y - top) / panel_height * 160.0;
                    Some((216.0..238.0).contains(&artwork_x)
                        && (22.0..42.0).contains(&artwork_y))
                });
            if button == BTN_LEFT && panel_hit == Some(true) {
                let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
            } else if panel_hit.is_none() {
                let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
                // Consume the dismissing click. In particular, a click on the
                // Dock badge must not dismiss and immediately reopen the panel
                // through normal Dock hit testing in the same event.
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            } else {
                // The panel surface owns clicks even where no control exists.
                self.desktop_panel_consumed_buttons.insert((device, button));
                self.request_all_output_frames();
                return;
            }
            if panel_hit == Some(true) {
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
            let location = pointer.current_location();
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
            return;
        }

        // System Settings owns its controls. Snap is global; automatic
        // Tiling applies only to the currently selected virtual workspace.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
        {
            if button == BTN_LEFT {
                let location = pointer.current_location();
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
            return;
        }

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
                let location = pointer.current_location();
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
                    && let Some(surface) = self.window_manager.active_workspace_surface()
                {
                    // The hit-tested card already carries its exact displayed preset.
                    let gap = self.tiling_configs[self.window_manager.active_workspace()].gap;
                    if let Some(zone) = preset.primary_zone(area, gap) {
                        // Explicit Snap placement opts this window out of
                        // automatic tiling without changing the workspace policy.
                        self.window_manager.set_toplevel_floating(&surface, true);
                        self.window_manager.set_toplevel_geometry(
                            &surface,
                            (zone.x, zone.y),
                            (zone.width, zone.height),
                        );
                        self.window_manager.raise_toplevel(&surface);
                        self.focus_surface(Some(surface));
                    }
                }
            }
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.desktop_panel_consumed_buttons.insert((device, button));
            self.request_all_output_frames();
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
                    let width = (size.width.saturating_mul(88) / 100).min(1280).max(1);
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
                            let width = (size.width.saturating_mul(88) / 100).min(1280).max(1);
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
                            let action = if (124.0..=150.0).contains(&y) && (800.0..=910.0).contains(&x) {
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
                            } else if let Some((peer, baseline)) = visible_device_rows.iter().find(|(peer, baseline)| {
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
                            } else { None };
                            action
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

    /// Resolves a click against the exact preview grid used by the GLES panel.
    fn window_preview_surface_at(
        &self,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> Option<smithay::reexports::wayland_server::protocol::wl_surface::WlSurface> {
        use std::hash::{Hash, Hasher};

        let output = self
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
                let rect = DesktopRect::new(
                    DesktopPoint::new(i32::try_from(origin.x).ok()?, i32::try_from(origin.y).ok()?),
                    size.width,
                    size.height,
                )?;
                rect.contains(DesktopPoint::new(
                    location.x.round() as i32,
                    location.y.round() as i32,
                ))
                .then_some(rect)
            })?;

        let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
        let snapshots = scene.window_preview_snapshots(256, 256);
        if snapshots.is_empty() {
            return None;
        }
        let inputs = snapshots
            .iter()
            .take(12)
            .map(|(id, _, snapshot)| DesktopWindowPreviewInput {
                id: id.clone(),
                width: snapshot.width(),
                height: snapshot.height(),
            })
            .collect::<Vec<_>>();
        let columns = if inputs.len() <= 2 {
            inputs.len() as u32
        } else {
            3
        };
        let output_scale = self
            .output_manager
            .registry()
            .iter()
            .filter(|candidate| candidate.is_enabled())
            .find(|candidate| {
                self.output_manager
                    .logical_bounds(candidate.id())
                    .ok()
                    .flatten()
                    .is_some_and(|bounds| {
                        let origin = bounds.origin();
                        let size = bounds.size();
                        i32::try_from(origin.x).ok() == Some(output.origin().x)
                            && i32::try_from(origin.y).ok() == Some(output.origin().y)
                            && size.width == output.width()
                            && size.height == output.height()
                    })
            })
            .map(|candidate| {
                candidate
                    .fractional_scale()
                    .map(|scale| scale.as_f64())
                    .unwrap_or_else(|| f64::from(candidate.scale()))
            })
            .unwrap_or(1.0);
        let panel_width_physical =
            (f64::from(output.width()) * output_scale).round().max(1.0) as u32;
        let panel_height_physical =
            (f64::from(output.height()) * output_scale).round().max(1.0) as u32;
        let panel_width = panel_width_physical
            .saturating_mul(3)
            .saturating_div(4)
            .clamp(1, 960);
        let panel_height = panel_width
            .saturating_mul(5)
            .saturating_div(8)
            .min(panel_height_physical.saturating_sub(32).max(1));
        let panel_width = (f64::from(panel_width) / output_scale).floor().max(1.0) as u32;
        let panel_height = (f64::from(panel_height) / output_scale).floor().max(1.0) as u32;
        let panel_origin = DesktopPoint::new(
            output.origin().x
                + i32::try_from(output.width().saturating_sub(panel_width) / 2).ok()?,
            output.origin().y
                + i32::try_from(output.height().saturating_sub(panel_height) / 2).ok()?,
        );
        let panel = DesktopRect::new(panel_origin, panel_width, panel_height)?;
        let previews = DesktopWindowPreviewLayout::grid(panel, &inputs, columns, 24, 16);
        let point = DesktopPoint::new(location.x.round() as i32, location.y.round() as i32);
        let preview_id = DesktopWindowPreviewLayout::preview_at(&previews, point)?.id();

        self.window_manager.mapped_toplevels().find_map(|toplevel| {
            let surface = toplevel.wl_surface();
            let mut identity = std::collections::hash_map::DefaultHasher::new();
            surface.id().hash(&mut identity);
            (format!("{:016x}", identity.finish()) == preview_id).then(|| surface.clone())
        })
    }

    /// Resolves the menu's output from its global logical anchor and builds
    /// the same constrained geometry used by the visual presentation layer.
    pub(super) fn context_menu_layout(
        &self,
        anchor: DesktopPosition,
    ) -> Option<DesktopContextMenuLayout> {
        let anchor_point = DesktopPoint::new(anchor.x, anchor.y);
        let output = self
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
                let origin =
                    DesktopPoint::new(i32::try_from(origin.x).ok()?, i32::try_from(origin.y).ok()?);
                let rect = DesktopRect::new(origin, size.width, size.height)?;
                rect.contains(anchor_point).then_some(rect)
            })?;
        DesktopContextMenuLayout::at(anchor_point, output)
    }

    /// Releases every button still held by any physical pointer before the
    /// native session is paused. This prevents a client from retaining a
    /// logically pressed button across a VT switch when libinput cannot
    /// deliver the corresponding physical release event.
    pub(crate) fn release_all_pointer_buttons(&mut self, time: u32) {
        let devices = self
            .pointer_manager
            .devices()
            .devices()
            .into_iter()
            .map(|device| device.id)
            .collect::<Vec<_>>();

        for device in devices {
            self.release_pointer_buttons_for_device(device, time);
        }
    }

    /// Synthesizes releases for buttons still held by a device being removed.
    pub(super) fn release_pointer_buttons_for_device(&mut self, device: InputDeviceId, time: u32) {
        let buttons = self.pointer_manager.take_buttons_released_by_device(device);
        if buttons.is_empty() {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        for button in buttons {
            if self
                .desktop_panel_consumed_buttons
                .remove(&(device, button))
            {
                continue;
            }
            pointer.button(
                self,
                &ButtonEvent {
                    serial: SERIAL_COUNTER.next_serial(),
                    time,
                    button,
                    state: ButtonState::Released,
                },
            );
        }
        pointer.frame(self);
    }
}

#[cfg(test)]
mod tests {
    use super::is_desktop_context_button;

    #[test]
    fn auxiliary_mouse_buttons_are_not_claimed_by_desktop_context_menus() {
        for button in [0x112, 0x113, 0x114, 0x115, 0x116] {
            assert!(!is_desktop_context_button(button));
        }
    }

    #[test]
    fn primary_and_secondary_buttons_remain_desktop_context_buttons() {
        assert!(is_desktop_context_button(0x110));
        assert!(is_desktop_context_button(0x111));
    }
}
