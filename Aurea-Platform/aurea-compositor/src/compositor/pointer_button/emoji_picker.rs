// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Emoji Picker pointer hit testing and selection.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_emoji_picker_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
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
                                    return true;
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
                return true;
            }

            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::DismissActivePanel);
            self.request_all_output_frames();
            // Continue normal routing so the outside click still reaches its target.
        }
        false
    }
}
