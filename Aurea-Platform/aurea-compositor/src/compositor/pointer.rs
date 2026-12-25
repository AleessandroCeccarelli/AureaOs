// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer capability initialization and relative motion routing.

use std::io;

use aurea_desktop_api::input::InputDeviceProvider;

use smithay::{
    input::pointer::{MotionEvent, PointerHandle},
    utils::{Point, SERIAL_COUNTER},
};

use super::{AureaCompositor, pointer_bounds::OutputGeometry};

impl AureaCompositor {
    /// Initializes the seat's Wayland pointer capability.
    pub fn initialize_pointer(&mut self) -> io::Result<()> {
        if self.seat.get_pointer().is_none() {
            let _pointer: PointerHandle<Self> = self.seat.add_pointer();
        }

        if self.seat.get_pointer().is_none() {
            return Err(io::Error::other(
                "Smithay did not retain the Wayland seat pointer capability",
            ));
        }

        tracing::info!("AureaOS Wayland pointer capability initialized");
        Ok(())
    }

    /// Routes relative device motion to the topmost client surface.
    ///
    /// Coordinates are maintained in global logical compositor space. Motion
    /// is constrained to the union of enabled output rectangles so the pointer
    /// cannot become stranded in desktop gaps or beyond a display edge.
    /// Absolute devices are handled separately because they require
    /// output-local mapping.
    pub fn handle_pointer_motion(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        delta: (f64, f64),
        unaccelerated_delta: (f64, f64),
        time: u32,
    ) {
        // Preserve sub-pixel precision, but never allow invalid backend values
        // to poison the shared seat cursor position.
        if !delta.0.is_finite()
            || !delta.1.is_finite()
            || !unaccelerated_delta.0.is_finite()
            || !unaccelerated_delta.1.is_finite()
        {
            tracing::warn!(
                device_id = device.0,
                "Discarded non-finite pointer motion sample"
            );
            return;
        }

        if self.pointing.pointer_settings_for(device).shake_to_locate() {
            if self.pointing.pointer_shake.update(
                device,
                aurea_input::MouseMotionDelta {
                    x: unaccelerated_delta.0,
                    y: unaccelerated_delta.1,
                },
                time,
            ) {
                self.pointing.cursor_locate_animation.trigger();
            }
        } else {
            self.pointing.pointer_shake.remove(device);
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        let current = self
            .pointer_position
            .current()
            .map(|position| position.coordinates())
            .unwrap_or_else(|| {
                let location = pointer.current_location();
                (location.x, location.y)
            });
        let requested = (current.0 + delta.0, current.1 + delta.1);
        let Some(location) = super::pointer_bounds::constrain_to_outputs(
            (requested.0, requested.1),
            self.display.output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .filter_map(|output| {
                    let bounds = self
                        .output_manager
                        .logical_bounds(output.id())
                        .ok()
                        .flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();

                    OutputGeometry::new(
                        origin.x as f64,
                        origin.y as f64,
                        f64::from(size.width),
                        f64::from(size.height),
                    )
                }),
        ) else {
            return;
        };

        self.pointing.pointer_position.set(location.0, location.1);
        self.commit_pointer_location(Point::from(location), time);
        let trail_sample_time = std::time::Instant::now();
        if self.pointing.cursor_locate_animation.is_active(trail_sample_time) {
            self.pointing.cursor_trail.record(Point::from(location), trail_sample_time);
        }
    }

    #[cfg(feature = "drm")]
    /// Routes an absolute pointer device to its assigned enabled output.
    ///
    /// Absolute coordinates are output-local. A single enabled output may be
    /// selected automatically; multi-output layouts require an explicit
    /// per-device assignment so the compositor never guesses which monitor
    /// owns the device. Touchscreens and tablet tools keep their dedicated
    /// paths.
    pub fn handle_pointer_motion_absolute<E>(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        event: &E,
        time: u32,
    ) -> bool
    where
        E: smithay::backend::input::AbsolutePositionEvent<
                smithay::backend::libinput::LibinputInputBackend,
            > + smithay::backend::input::Event<smithay::backend::libinput::LibinputInputBackend>,
    {
        let Some(output_id) = self.absolute_pointer_output(device) else {
            tracing::debug!(
                device_id = device.0,
                "Absolute pointer motion ignored: explicit output assignment required"
            );
            return false;
        };
        let bounds = self.display.output_manager.logical_bounds(output_id).ok().flatten();
        let Some(bounds) = bounds else {
            return false;
        };

        let origin = bounds.origin();
        let size = bounds.size();
        if size.width == 0 || size.height == 0 {
            return false;
        }

        let width = size.width;
        let height = size.height;
        let (Ok(event_width), Ok(event_height)) = (i32::try_from(width), i32::try_from(height))
        else {
            return false;
        };
        let requested = (
            origin.x as f64
                + event.x_transformed(event_width) / f64::from(width) * f64::from(width - 1),
            origin.y as f64
                + event.y_transformed(event_height) / f64::from(height) * f64::from(height - 1),
        );
        let Some(output_geometry) = OutputGeometry::new(
            origin.x as f64,
            origin.y as f64,
            f64::from(width),
            f64::from(height),
        ) else {
            return false;
        };
        let Some(location) =
            super::pointer_bounds::constrain_to_outputs(requested, [output_geometry])
        else {
            return false;
        };

        self.pointing.pointer_position.set(location.0, location.1);
        self.commit_pointer_location(Point::from(location), time)
    }

    /// Commits a validated global pointer location to Smithay and schedules
    /// presentation on every enabled output.
    ///
    /// Relative and absolute devices share this final stage so focus updates,
    /// Wayland pointer frames and native cursor redraws cannot diverge.
    fn commit_pointer_location(
        &mut self,
        location: Point<f64, smithay::utils::Logical>,
        time: u32,
    ) -> bool {
        let shell_location = super::pointer_location::PointerLocation::new(location.x, location.y);
        self.update_clipboard_flyout_hover(shell_location);
        self.update_notification_toast_hover(shell_location);
        self.update_quick_slider_drag(shell_location);

        // A pressed speed-slider thumb owns pointer motion until primary-button
        // release. Convert the current panel-local position to the same bounded
        // percentage used by libinput's per-device acceleration setting.
        if let Some(device_id) = self.pointing.touchpad_speed_drag {
            if self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
                && self.desktop_interactions.settings_section()
                    == aurea_desktop_api::desktop_interaction::SettingsSection::Pointing
                && self.pointing.pointing_settings_tab == crate::render::PointingSettingsTab::Touchpad
            {
                let settings_hit = {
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
                            let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                            let panel_height = (panel_width * 82.0 / 88.0)
                                .min((size.height as f32 - 32.0).max(1.0));
                            let left = origin.x as f32 + (size.width as f32 - panel_width) / 2.0;
                            let top = origin.y as f32 + (size.height as f32 - panel_height) / 2.0;
                            // Settings artwork and pointer hit-testing share the
                            // same 960x600 logical canvas.
                            let sx = panel_width / 960.0;
                            let sy = panel_height / 600.0;
                            let x = (location.x as f32 - left) / sx;
                            let y = (location.y as f32 - top) / sy;
                            ((0.0..960.0).contains(&x) && (0.0..600.0).contains(&y)).then_some((
                                output.id(),
                                x,
                                y,
                            ))
                        })
                };
                if let Some((output, artwork_x, artwork_y)) = settings_hit {
                    let _ = output;
                    let devices = self.pointing_devices().devices();
                    let index = devices
                        .iter()
                        .filter(|entry| {
                            entry.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                        })
                        .position(|entry| entry.id == device_id);
                    if let Some(index) = index {
                        let card_top = 140.0 + index as f32 * 100.0;
                        if (card_top + 33.0..card_top + 47.0).contains(&artwork_y)
                            && (450.0..550.0).contains(&artwork_x)
                        {
                            let speed = (((artwork_x - 450.0) / 100.0) * 200.0 - 100.0)
                                .round()
                                .clamp(-100.0, 100.0) as i8;
                            let current = self.touchpad_settings_for(device_id);
                            let updated = current.with_pointer_speed_percent(speed);
                            if updated != current
                                && self.set_touchpad_device_settings(device_id, updated)
                            {
                                self.request_all_output_frames();
                            }
                        }
                    }
                }
            } else {
                self.pointing.touchpad_speed_drag = None;
            }
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return false;
        };

        // Hovering the compositor-owned Maximize caption control opens
        // the same Snap Layout picker as Super+Z. The panel remains open
        // while the pointer moves from the control to one of its layout cards.
        let snap_enabled = self
            .tiling_settings
            .window_management()
            .snapshot()
            .snap_enabled;
        let over_maximize =
            self.windowing.window_manager
                .caption_action_at(location)
                .is_some_and(|(_, action)| {
                    action == crate::window_manager::CaptionAction::ToggleMaximize
                });
        if snap_enabled
            && over_maximize
            && self.desktop_interactions.active_panel().is_none()
            && self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowSnapLayouts)
                .is_err()
        {
            tracing::debug!("Shell Snap Layouts receiver is no longer available");
        }

        // Keep the highlighted Emoji Picker cell synchronized with pointer
        // hover, not only clicks. This makes the selected glyph preview visible
        // before activation and keeps mouse and keyboard selection on one model.
        if self.desktop_interactions.active_panel()
            == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::EmojiPicker)
        {
            let search = self.desktop_interactions.emoji_picker_search_controller();
            let panel_cell = self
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
                    let left = origin.x as f32 + (size.width as f32 - panel_width) / 2.0;
                    let top = origin.y as f32 + (size.height as f32 - panel_height) / 2.0;
                    let x = location.x as f32 - left;
                    let y = location.y as f32 - top;
                    if !(0.0..panel_width).contains(&x) || !(0.0..panel_height).contains(&y) {
                        return None;
                    }

                    let artwork_x = x / panel_width * 256.0;
                    let artwork_y = y / panel_height * 160.0;
                    let column = (0..6).find(|column| {
                        let cell_left = 23.0 + *column as f32 * 36.0;
                        (cell_left..cell_left + 32.0).contains(&artwork_x)
                    })?;
                    let row = (0..2).find(|row| {
                        let cell_top = 98.0 + *row as f32 * 28.0;
                        (cell_top..cell_top + 23.0).contains(&artwork_y)
                    })?;
                    Some((search.selected_index() / 12) * 12 + row * 6 + column)
                });

            if let Some(index) = panel_cell {
                let recents = self
                    .desktop_interactions
                    .emoji_picker_recents_controller()
                    .snapshot();
                let results = aurea_text_services::emoji::picker_page(
                    &search.query(),
                    search.category(),
                    &recents,
                );
                if index < results.len() && search.selected_index() != index {
                    search.set_selected_index(index, results.len());
                }
            }
        }

        if self.windowing.snap_assist.is_some() {
            self.update_snap_assist_hover(location.x.round() as i32, location.y.round() as i32);
        }

        self.update_dock_reveal(location);
        // Dock preview requests follow the same constrained pointer path as
        // mouse and touchpad input, and are cleared when the pointer leaves
        // both the pinned icon and the preview panel.
        self.update_dock_preview_hover(location);

        let focus = {
            let scene = crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
            scene.surface_under(location).map(|(surface, origin, _)| {
                (
                    surface,
                    Point::from((f64::from(origin.x), f64::from(origin.y))),
                )
            })
        };

        pointer.motion(
            self,
            focus,
            &MotionEvent {
                location,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        pointer.frame(self);
        self.request_all_output_frames();
        true
    }
}
