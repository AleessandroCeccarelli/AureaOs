// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock application hover hit testing and preview-request lifecycle.

use aurea_desktop_api::desktop::{DockPresentationRect, DockPreviewSnapshot, DockPreviewWindow};
use smithay::utils::{Logical, Point};

use super::super::AureaCompositor;

const PREVIEW_CARD_HEIGHT: f32 = 142.0;
const PREVIEW_GAP: f32 = 10.0;
const PREVIEW_PADDING: f32 = 12.0;
const PREVIEW_HEADER: f32 = 34.0;
const PREVIEW_EDGE: f32 = 12.0;
const PREVIEW_PANEL_GAP: f32 = 12.0;
const MAX_PREVIEW_WINDOWS: usize = 8;

impl AureaCompositor {
    /// Opens a preview from a running-app icon or keeps it alive while the
    /// pointer is over its panel. Pinned Quick Launch entries are deliberately
    /// excluded: they launch applications but never own previews or badges.
    pub(in crate::compositor) fn update_dock_preview_hover(&self, location: Point<f64, Logical>) -> bool {
        let active_presentation = self.dock_previews.presentation(std::time::Instant::now());
        let active = active_presentation.as_ref().map(|presentation| &presentation.snapshot);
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
            let motion = self
                .dock_presentation
                .dock_presentation(std::time::Instant::now());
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
            if let Some((app_index, app_id)) = running_app_ids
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
            {
                let mut windows = running_windows
                    .iter()
                    .filter(|window| window.app_id == *app_id)
                    .collect::<Vec<_>>();
                // Match the taskbar convention: put the currently focused
                // window first, then keep the remaining group stable.
                // This makes the most immediately relevant window the first
                // card without reshuffling the group on every pointer frame.
                windows.sort_by_key(|window| (!window.focused, window.window_id));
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
                let _ = app_index;
                break;
            }

            if let (Some(active), Some(active_presentation)) = (active, active_presentation.as_ref()) {
                let ids = active
                    .windows
                    .iter()
                    .map(|window| window.window_id)
                    .collect::<Vec<_>>();
                let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
                let visible_ids = scene.dock_preview_window_ids(&ids);
                let available_width =
                    output_size.0 - PREVIEW_EDGE * 2.0 - PREVIEW_PADDING * 2.0;
                let card_width = PREVIEW_CARD_WIDTH.min(available_width);
                let max_columns = (((available_width + PREVIEW_GAP)
                    / (card_width + PREVIEW_GAP))
                    .floor() as usize)
                    .max(1);
                let available_panel_height =
                    dock.surface.y - PREVIEW_PANEL_GAP - PREVIEW_EDGE;
                let available_card_height = available_panel_height
                    - PREVIEW_PADDING * 2.0
                    - PREVIEW_HEADER;
                let max_rows = if available_card_height >= PREVIEW_CARD_HEIGHT {
                    (((available_card_height + PREVIEW_GAP)
                        / (PREVIEW_CARD_HEIGHT + PREVIEW_GAP))
                        .floor() as usize)
                        .max(1)
                } else {
                    0
                };
                let columns = max_columns.min(visible_ids.len()).min(MAX_PREVIEW_WINDOWS);
                let count = visible_ids
                    .len()
                    .min(MAX_PREVIEW_WINDOWS)
                    .min(columns.saturating_mul(max_rows));
                if count > 0 && card_width >= 120.0 {
                    let columns = columns.min(count);
                    let rows = count.div_ceil(columns);
                        let panel_width = PREVIEW_PADDING * 2.0
                            + columns as f32 * card_width
                            + columns.saturating_sub(1) as f32 * PREVIEW_GAP;
                        let panel_height = PREVIEW_PADDING * 2.0
                            + PREVIEW_HEADER
                            + rows as f32 * PREVIEW_CARD_HEIGHT
                            + rows.saturating_sub(1) as f32 * PREVIEW_GAP;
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
                        let panel_x = (anchor_x - panel_width / 2.0).clamp(
                            PREVIEW_EDGE,
                            (output_size.0 - PREVIEW_EDGE - panel_width).max(PREVIEW_EDGE),
                        );
                        let panel_y = dock.surface.y - PREVIEW_PANEL_GAP - panel_height;
                        let panel = DockPresentationRect {
                            x: panel_x,
                            y: panel_y,
                            width: panel_width,
                            height: panel_height,
                        };
                        let Some(panel) = aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
                            active_presentation.progress,
                        ).and_then(|transform| transform.apply_bottom_anchored(panel, anchor_x)) else {
                            continue;
                        };
                        // Keep the preview alive while the pointer travels
                        // between its animated panel and the owning Dock icon.
                        // The bridge follows the panel's moving lower edge.
                        // Use the full animated panel width for the pointer corridor.
                        // A narrow, card-sized bridge could dismiss the group when
                        // the pointer entered a side card from the owning icon.
                        let bridge = DockPresentationRect {
                            x: panel.x,
                            y: panel.y + panel.height,
                            width: panel.width,
                            height: (dock.surface.y - panel.y - panel.height).max(0.0),
                        };
                        if panel_y >= PREVIEW_EDGE
                            && panel_y + panel_height <= output_size.1
                            && (panel.contains(local) || bridge.contains(local))
                        {
                            next = Some(active.clone());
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
        let preview_presentation = self.dock_previews.presentation(std::time::Instant::now())?;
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

        for output in self.output_manager.registry().iter().filter(|output| output.is_enabled()) {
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
            if local.0 < 0.0 || local.1 < 0.0
                || local.0 >= size.width as f32 || local.1 >= size.height as f32
            {
                continue;
            }

            let style = self.dock_presentation.style();
            let motion = self.dock_presentation.dock_presentation(std::time::Instant::now());
            if !motion.visible {
                return None;
            }
            let Some(dock) = style.presentation((size.width as f32, size.height as f32), true) else {
                continue;
            };
            let available_width = size.width as f32 - PREVIEW_EDGE * 2.0 - PREVIEW_PADDING * 2.0;
            let card_width = PREVIEW_CARD_WIDTH.min(available_width);
            if card_width < 120.0 {
                return None;
            }
            let max_columns = (((available_width + PREVIEW_GAP) / (card_width + PREVIEW_GAP))
                .floor() as usize).max(1);
            let available_panel_height = dock.surface.y - PREVIEW_PANEL_GAP - PREVIEW_EDGE;
            let available_card_height =
                available_panel_height - PREVIEW_PADDING * 2.0 - PREVIEW_HEADER;
            let max_rows = if available_card_height >= PREVIEW_CARD_HEIGHT {
                (((available_card_height + PREVIEW_GAP)
                    / (PREVIEW_CARD_HEIGHT + PREVIEW_GAP))
                    .floor() as usize)
                    .max(1)
            } else {
                0
            };
            let columns = max_columns.min(visible_ids.len()).min(MAX_PREVIEW_WINDOWS);
            let visible_count = visible_ids
                .len()
                .min(MAX_PREVIEW_WINDOWS)
                .min(columns.saturating_mul(max_rows));
            if visible_count == 0 {
                return None;
            }
            let columns = columns.min(visible_count);
            let rows = visible_count.div_ceil(columns);
            let panel_width = PREVIEW_PADDING * 2.0
                + columns as f32 * card_width
                + columns.saturating_sub(1) as f32 * PREVIEW_GAP;
            let panel_height = PREVIEW_PADDING * 2.0
                + PREVIEW_HEADER
                + rows as f32 * PREVIEW_CARD_HEIGHT
                + rows.saturating_sub(1) as f32 * PREVIEW_GAP;
            let running_windows = self.dock_windows.snapshot();
            let mut running_app_ids = Vec::<String>::new();
            for window in &running_windows {
                if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                    running_app_ids.push(window.app_id.clone());
                }
            }
            let anchor_x = running_app_ids.iter().position(|id| id == &preview.app_id)
                .and_then(|index| dock.running_application_icon_rect(
                    index,
                    running_app_ids.len(),
                    self.dock_presentation.running_apps_scroll_offset(),
                ))
                .map(|rect| rect.x + rect.width / 2.0)
                .unwrap_or(size.width as f32 / 2.0);
            let panel_x = (anchor_x - panel_width / 2.0)
                .clamp(PREVIEW_EDGE, (size.width as f32 - PREVIEW_EDGE - panel_width).max(PREVIEW_EDGE));
            let panel_y = dock.surface.y - PREVIEW_PANEL_GAP - panel_height;
            if panel_y < PREVIEW_EDGE || panel_y + panel_height > size.height as f32 {
                continue;
            }
            // Hit targets use the exact same animated panel transform as the
            // renderer. A card cannot be clicked at its final resting position
            // while it is visibly travelling toward or away from the Dock.
            let transform = aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
                preview_presentation.progress,
            )?;
            let panel_motion = transform.apply_bottom_anchored(
                DockPresentationRect {
                    x: panel_x,
                    y: panel_y,
                    width: panel_width,
                    height: panel_height,
                },
                anchor_x,
            )?;

            for (index, window_id) in visible_ids.iter().take(visible_count).enumerate() {
                let column = index % columns;
                let row = index / columns;
                let card = DockPresentationRect {
                    x: panel_motion.x
                        + (PREVIEW_PADDING + column as f32 * (card_width + PREVIEW_GAP))
                            * transform.scale,
                    y: panel_motion.y
                        + (PREVIEW_PADDING + PREVIEW_HEADER
                            + row as f32 * (PREVIEW_CARD_HEIGHT + PREVIEW_GAP))
                            * transform.scale,
                    width: card_width * transform.scale,
                    height: PREVIEW_CARD_HEIGHT * transform.scale,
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
