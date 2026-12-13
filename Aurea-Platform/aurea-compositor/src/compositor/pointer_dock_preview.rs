// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock application hover hit testing and preview-request lifecycle.

use aurea_desktop_api::desktop::{DockPresentationRect, DockPreviewSnapshot, DockPreviewWindow};
use smithay::utils::{Logical, Point};

use super::AureaCompositor;

const TERMINAL_ICON_X: f32 = 112.0;
const TERMINAL_ICON_SIZE: f32 = 30.0;
const PREVIEW_CARD_WIDTH: f32 = 208.0;
const PREVIEW_CARD_HEIGHT: f32 = 142.0;
const PREVIEW_GAP: f32 = 10.0;
const PREVIEW_PADDING: f32 = 12.0;
const PREVIEW_HEADER: f32 = 34.0;
const PREVIEW_EDGE: f32 = 12.0;
const PREVIEW_PANEL_GAP: f32 = 12.0;
const MAX_PREVIEW_WINDOWS: usize = 8;

impl AureaCompositor {
    /// Tracks hover over the pinned Terminal icon and its preview panel.
    ///
    /// The current Dock artwork exposes Terminal as its only application
    /// button. Additional buttons can be added by extending the same hit-test
    /// table without changing the preview controller or renderer contract.
    pub(super) fn update_dock_preview_hover(&self, location: Point<f64, Logical>) -> bool {
        let active = self.dock_previews.snapshot();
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

            let terminal_trigger = DockPresentationRect {
                x: TERMINAL_ICON_X,
                y: dock.surface.y + (dock.surface.height - TERMINAL_ICON_SIZE) / 2.0,
                width: TERMINAL_ICON_SIZE,
                height: TERMINAL_ICON_SIZE,
            };
            if terminal_trigger.contains(local) {
                next = self.terminal_preview_snapshot();
                break;
            }

            if let Some(active) = active.as_ref() {
                let ids = active
                    .windows
                    .iter()
                    .map(|window| window.window_id)
                    .collect::<Vec<_>>();
                let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
                let snapshots = scene.dock_window_preview_snapshots(&ids, 256, 160);
                let count = snapshots.len().min(MAX_PREVIEW_WINDOWS);
                if count > 0 {
                    let available_width =
                        output_size.0 - PREVIEW_EDGE * 2.0 - PREVIEW_PADDING * 2.0;
                    let card_width = PREVIEW_CARD_WIDTH.min(available_width);
                    if card_width >= 120.0 {
                        let columns = (((available_width + PREVIEW_GAP)
                            / (card_width + PREVIEW_GAP))
                            .floor() as usize)
                            .max(1)
                            .min(count);
                        let rows = count.div_ceil(columns);
                        let panel_width = PREVIEW_PADDING * 2.0
                            + columns as f32 * card_width
                            + columns.saturating_sub(1) as f32 * PREVIEW_GAP;
                        let panel_height = PREVIEW_PADDING * 2.0
                            + PREVIEW_HEADER
                            + rows as f32 * PREVIEW_CARD_HEIGHT
                            + rows.saturating_sub(1) as f32 * PREVIEW_GAP;
                        let anchor_x = dock.surface.x + TERMINAL_ICON_X + TERMINAL_ICON_SIZE / 2.0;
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
                        if panel_y >= PREVIEW_EDGE
                            && panel_y + panel_height <= output_size.1
                            && panel.contains(local)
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

    fn terminal_preview_snapshot(&self) -> Option<DockPreviewSnapshot> {
        let windows = self.dock_windows.snapshot();
        let mut matching = windows
            .into_iter()
            .filter(|window| window.app_id.to_ascii_lowercase().contains("terminal"))
            .collect::<Vec<_>>();
        matching.sort_by_key(|window| window.window_id);
        if matching.is_empty() {
            return None;
        }
        Some(DockPreviewSnapshot {
            app_id: matching[0].app_id.clone(),
            windows: matching
                .into_iter()
                .map(|window| DockPreviewWindow {
                    window_id: window.window_id,
                    title: window.title,
                    workspace: window.workspace,
                    focused: window.focused,
                    minimized: window.minimized,
                })
                .collect(),
        })
    }
}
