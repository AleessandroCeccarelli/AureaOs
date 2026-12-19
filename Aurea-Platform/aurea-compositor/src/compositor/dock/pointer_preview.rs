// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock application hover hit testing and preview-request lifecycle.

use aurea_desktop_api::desktop::{DockPresentationRect, DockPreviewSnapshot, DockPreviewWindow};
use smithay::utils::{Logical, Point};

use super::super::AureaCompositor;

impl AureaCompositor {
    /// Opens a preview from a running-app icon or keeps it alive while the
    /// pointer is over its panel. Pinned Quick Launch entries are deliberately
    /// excluded: they launch applications but never own previews or badges.
    pub(in crate::compositor) fn update_dock_preview_hover(
        &self,
        location: Point<f64, Logical>,
    ) -> bool {
        // Sample all Dock and preview transitions against one frame timestamp.
        // Separate clock reads can otherwise make the hit target and its
        // animated panel disagree by a frame near transition boundaries.
        let frame_time = std::time::Instant::now();
        let active_presentation = self.dock_previews.presentation(frame_time);
        let active = active_presentation
            .as_ref()
            .map(|presentation| &presentation.snapshot);
        let mut next = None;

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
            let local = (
                (location.x - origin.x as f64) as f32,
                (location.y - origin.y as f64) as f32,
            );
            if local.0 < 0.0
                || local.1 < 0.0
                || local.0 >= size.width as f32
                || local.1 >= size.height as f32
            {
                continue;
            }

            let output_size = (size.width as f32, size.height as f32);
            let style = self.dock_presentation.style();
            let motion = self.dock_presentation.dock_presentation(frame_time);
            let Some(dock) = style.presentation(output_size, motion.visible) else {
                break;
            };
            if !dock.visible {
                break;
            }

            let running_windows = self.dock_windows.snapshot();
            let mut running_app_ids = Vec::<String>::new();
            for window in &running_windows {
                if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                    running_app_ids.push(window.app_id.clone());
                }
            }
            if let Some(app_id) = running_app_ids
                .iter()
                .enumerate()
                .find(|(index, _)| {
                    dock.running_application_icon_rect(
                        *index,
                        running_app_ids.len(),
                        self.dock_presentation.running_apps_scroll_offset(),
                    )
                    .is_some_and(|icon| icon.contains((local.0, local.1 - motion.offset_y)))
                })
                .map(|(_, app_id)| app_id)
            {
                let mut windows = running_windows
                    .iter()
                    .filter(|window| window.app_id == *app_id)
                    .collect::<Vec<_>>();
                // Match the taskbar convention: put the currently focused
                // window first while preserving the compositor's existing
                // order for the rest of the group. A window-ID tie-breaker
                // would reshuffle cards when IDs are recycled or reordered.
                windows.sort_by_key(|window| !window.focused);
                if !windows.is_empty() {
                    next = Some(DockPreviewSnapshot {
                        app_id: app_id.clone(),
                        windows: windows
                            .into_iter()
                            .map(|window| DockPreviewWindow {
                                window_id: window.window_id,
                                title: window.title.clone(),
                                workspace: window.workspace,
                                focused: window.focused,
                                minimized: window.minimized,
                            })
                            .collect(),
                    });
                }
                break;
            }

            if let (Some(active), Some(active_presentation)) =
                (active, active_presentation.as_ref())
            {
                let ids = active
                    .windows
                    .iter()
                    .map(|window| window.window_id)
                    .collect::<Vec<_>>();
                let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
                let visible_ids = scene.dock_preview_window_ids(&ids);
                let anchor_x = running_app_ids
                    .iter()
                    .position(|app_id| app_id == &active.app_id)
                    .and_then(|index| {
                        dock.running_application_icon_rect(
                            index,
                            running_app_ids.len(),
                            self.dock_presentation.running_apps_scroll_offset(),
                        )
                    })
                    .map(|rect| rect.x + rect.width / 2.0)
                    .unwrap_or(output_size.0 / 2.0);
                if let Some(layout) = aurea_desktop_api::desktop::DockPreviewPanelLayout::for_output(
                    output_size,
                    dock.surface.y,
                    anchor_x,
                    visible_ids.len(),
                ) {
                    if let Some(transform) =
                        aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
                            active_presentation.progress,
                        )
                    {
                        if let Some(panel) = transform.apply_bottom_anchored(layout.panel, anchor_x)
                        {
                            // Keep the preview alive across the exact animated
                            // panel bounds and the corridor leading back to Dock.
                            // The corridor tracks Dock's own vertical transition.
                            let dock_top = dock.surface.y + motion.offset_y;
                            let bridge = DockPresentationRect {
                                x: panel.x,
                                y: panel.y + panel.height,
                                width: panel.width,
                                height: (dock_top - panel.y - panel.height).max(0.0),
                            };
                            if panel.contains(local) || bridge.contains(local) {
                                next = Some(active.clone());
                            }
                        }
                    }
                }
            }
            break;
        }

        self.dock_previews.publish(next)
    }

    /// Returns the mapped window represented by a visible preview card.
    ///
    /// Card geometry mirrors the Dock preview renderer so the visual card and
    /// its pointer target remain identical across output sizes.
    pub(in crate::compositor) fn dock_preview_window_at(
        &self,
        location: Point<f64, Logical>,
    ) -> Option<u64> {
        // Keep preview geometry and Dock visibility on the same sampled
        // frame so pointer targets follow the exact panel position rendered.
        let frame_time = std::time::Instant::now();
        let preview_presentation = self.dock_previews.presentation(frame_time)?;
        let preview = &preview_presentation.snapshot;
        let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
        let window_ids = preview
            .windows
            .iter()
            .map(|window| window.window_id)
            .collect::<Vec<_>>();
        let visible_ids = scene.dock_preview_window_ids(&window_ids);
        if visible_ids.is_empty() {
            return None;
        }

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
            let local = (
                (location.x - origin.x as f64) as f32,
                (location.y - origin.y as f64) as f32,
            );
            if local.0 < 0.0
                || local.1 < 0.0
                || local.0 >= size.width as f32
                || local.1 >= size.height as f32
            {
                continue;
            }

            let style = self.dock_presentation.style();
            let motion = self.dock_presentation.dock_presentation(frame_time);
            if !motion.visible {
                return None;
            }
            let Some(dock) = style.presentation((size.width as f32, size.height as f32), true)
            else {
                continue;
            };
            let running_windows = self.dock_windows.snapshot();
            let mut running_app_ids = Vec::<String>::new();
            for window in &running_windows {
                if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                    running_app_ids.push(window.app_id.clone());
                }
            }
            let anchor_x = running_app_ids
                .iter()
                .position(|id| id == &preview.app_id)
                .and_then(|index| {
                    dock.running_application_icon_rect(
                        index,
                        running_app_ids.len(),
                        self.dock_presentation.running_apps_scroll_offset(),
                    )
                })
                .map(|rect| rect.x + rect.width / 2.0)
                .unwrap_or(size.width as f32 / 2.0);
            let Some(layout) = aurea_desktop_api::desktop::DockPreviewPanelLayout::for_output(
                (size.width as f32, size.height as f32),
                dock.surface.y,
                anchor_x,
                visible_ids.len(),
            ) else {
                // A compact output may not have enough room for the preview.
                // Keep checking other enabled outputs instead of aborting the
                // entire hit test on the first unsuitable monitor.
                continue;
            };
            if layout.cards.is_empty() {
                continue;
            }
            // Hit targets use the exact same animated panel transform as the
            // renderer. A card cannot be clicked at its final resting position
            // while it is visibly travelling toward or away from the Dock.
            let transform = aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
                preview_presentation.progress,
            )?;
            let panel_motion = transform.apply_bottom_anchored(layout.panel, anchor_x)?;

            for (window_id, resting_card) in visible_ids.iter().zip(layout.cards.iter()) {
                let card = DockPresentationRect {
                    x: panel_motion.x + (resting_card.x - layout.panel.x) * transform.scale,
                    y: panel_motion.y + (resting_card.y - layout.panel.y) * transform.scale,
                    width: resting_card.width * transform.scale,
                    height: resting_card.height * transform.scale,
                };
                if card.contains(local) {
                    return Some(*window_id);
                }
            }
            return None;
        }
        None
    }
}
