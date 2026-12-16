// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer capability initialization and relative motion routing.

use std::io;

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
        delta: Point<f64, smithay::utils::Logical>,
        unaccelerated_delta: Point<f64, smithay::utils::Logical>,
        time: u32,
    ) {
        // Preserve sub-pixel precision, but never allow invalid backend values
        // to poison the shared seat cursor position.
        if !delta.x.is_finite()
            || !delta.y.is_finite()
            || !unaccelerated_delta.x.is_finite()
            || !unaccelerated_delta.y.is_finite()
        {
            tracing::warn!(
                device_id = device.0,
                "Discarded non-finite pointer motion sample"
            );
            return;
        }

        if self.pointer_settings_for(device).shake_to_locate() {
            if self.pointer_shake.update(device, unaccelerated_delta, time) {
                self.cursor_locate_animation.trigger();
            }
        } else {
            self.pointer_shake.remove(device);
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        let current = pointer.current_location();
        let requested = Point::from((current.x + delta.x, current.y + delta.y));
        let Some(location) = super::pointer_bounds::constrain_to_outputs(
            requested,
            self.output_manager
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

        if self.clipboard_scrollbar_drag == Some(device)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::ClipboardHistory)
        {
            let target = self
                .output_manager
                .registry()
                .iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    let panel_width = (size.width as f32 * 0.42).clamp(1.0, 560.0);
                    let panel_height = (panel_width * 58.0 / 42.0)
                        .min((size.height as f32 - 32.0).max(1.0));
                    let left = origin.x as f64 + f64::from((size.width as f32 - panel_width) / 2.0);
                    let top = origin.y as f64 + f64::from((size.height as f32 - panel_height) / 2.0);
                    let panel_right = left + f64::from(panel_width);
                    let panel_bottom = top + f64::from(panel_height);
                    if location.x < left
                        || location.x >= panel_right
                        || location.y < top
                        || location.y >= panel_bottom
                    {
                        return None;
                    }
                    let artwork_y = (location.y - top) / f64::from(panel_height) * 160.0;
                    // Keep the drag captured across the panel surface and clamp
                    // at either end of the scrollbar track, as native scrollbars do.
                    Some(((artwork_y - 74.0) / 72.0).clamp(0.0, 1.0))
                });
            if let Some(fraction) = target {
                let snapshot = self.desktop_interactions.clipboard_history();
                let maximum_offset = snapshot.entries.len().saturating_sub(
                    aurea_desktop_api::desktop_interaction::CLIPBOARD_HISTORY_VISIBLE_ROWS,
                );
                let offset = (fraction * maximum_offset as f64).round() as usize;
                if self.desktop_interactions.set_clipboard_history_scroll_offset(offset) {
                    self.request_all_output_frames();
                }
            }
        }

        self.commit_pointer_location(location, time);
        let trail_sample_time = std::time::Instant::now();
        if self.cursor_locate_animation.is_active(trail_sample_time) {
            self.cursor_trail.record(location, trail_sample_time);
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
        let bounds = self.output_manager.logical_bounds(output_id).ok().flatten();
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
        let requested = Point::from((
            origin.x as f64
                + event.x_transformed(event_width) / f64::from(width) * f64::from(width - 1),
            origin.y as f64
                + event.y_transformed(event_height) / f64::from(height) * f64::from(height - 1),
        ));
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

        self.commit_pointer_location(location, time)
    }

    /// Updates Auto-hide reveal from the global pointer location.
    ///
    /// The edge trigger is evaluated against each enabled output's own logical
    /// bounds, so adjacent and vertically stacked monitors do not share a
    /// guessed origin. Once revealed, the Dock remains available while the
    /// pointer is in its lower 80 logical-pixel interaction band.
    fn update_dock_reveal(&self, location: Point<f64, smithay::utils::Logical>) {
        use aurea_desktop_api::desktop::DockPresentationMode;

        let style = self.dock_presentation.style();
        let visible = match style.mode {
            DockPresentationMode::AlwaysVisible => true,
            DockPresentationMode::Intelligent => {
                if !self.window_manager.active_window_is_fullscreen() {
                    true
                } else {
                    self.output_manager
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
                            let bottom = origin.y as f64 + f64::from(size.height);
                            let left = origin.x as f64;
                            let right = left + f64::from(size.width);
                            Some(
                                location.x >= left
                                    && location.x < right
                                    && location.y >= bottom - 2.0
                                    && location.y <= bottom,
                            )
                        })
                        .any(|at_edge| at_edge)
                }
            }
            DockPresentationMode::AutoHide => self
                .output_manager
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
                    let left = origin.x as f64;
                    let top = origin.y as f64;
                    let right = left + f64::from(size.width);
                    let bottom = top + f64::from(size.height);
                    let inside = location.x >= left
                        && location.x < right
                        && location.y >= top
                        && location.y <= bottom;
                    if !inside {
                        return None;
                    }
                    let edge_reveal = location.y >= bottom - 2.0;
                    let dock_hover = location.y >= bottom - 80.0;
                    Some(edge_reveal || dock_hover)
                })
                .any(|revealed| revealed),
        };
        self.dock_presentation.set_dock_visible(visible);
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
            self.window_manager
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

        if self.snap_assist.is_some() {
            self.update_snap_assist_hover(location.x.round() as i32, location.y.round() as i32);
        }

        self.update_dock_reveal(location);
        // Dock preview requests follow the same constrained pointer path as
        // mouse and touchpad input, and are cleared when the pointer leaves
        // both the pinned icon and the preview panel.
        self.update_dock_preview_hover(location);

        let focus = {
            let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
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
