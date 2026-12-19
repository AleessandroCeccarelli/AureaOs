// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling for the Launcher clipboard-history flyout.

use aurea_desktop_api::desktop_interaction::clipboard_history_layout::{
    ClipboardFlyoutHit, flyout_rect, hit_test, toggle_rect,
};
use aurea_desktop_api::desktop_interaction::{ClipboardHistoryPanelRequest, DesktopInteraction};
use smithay::utils::{Logical, Point};

use super::AureaCompositor;

impl AureaCompositor {
    /// Win+V: shows the clipboard-history flyout, opening the Launcher it
    /// belongs to when needed, and closes it when pressed again.
    pub(crate) fn show_clipboard_history(&mut self) -> bool {
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        let launcher_visible = self
            .dock_presentation
            .launcher_presentation(std::time::Instant::now())
            .visible;
        let sent = if launcher_visible {
            panel.toggle();
            true
        } else {
            panel.set_open(true);
            self.desktop_interactions
                .send(DesktopInteraction::ToggleLauncher)
                .is_ok()
        };
        if !sent {
            panel.set_open(false);
        }
        self.request_all_output_frames();
        sent
    }

    /// Handles a primary press against the flyout toggle or the open flyout.
    ///
    /// Returns `true` when the press was consumed. Must only be called while
    /// the Launcher is visible; `progress` is its sampled transition.
    pub(crate) fn handle_clipboard_flyout_press(
        &mut self,
        location: Point<f64, Logical>,
        launcher_progress: f32,
    ) -> bool {
        let style = self.dock_presentation.style();
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        let hit = self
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
                let output_size = (size.width as f32, size.height as f32);
                let presentation = style.presentation(output_size, true)?;
                let launcher =
                    presentation.launcher_panel_rect_at_progress(output_size, launcher_progress)?;
                let point = (
                    (location.x - origin.x as f64) as f32,
                    (location.y - origin.y as f64) as f32,
                );
                if toggle_rect(launcher).contains(point) {
                    return Some(None);
                }
                let flyout = flyout_rect(launcher, output_size)?;
                let snapshot = panel.snapshot();
                hit_test(flyout, point, snapshot.enabled, snapshot.entries.len())
                    .map(|hit| Some((hit, snapshot)))
            });

        let consumed = match hit {
            Some(None) => {
                panel.toggle();
                true
            }
            Some(Some((ClipboardFlyoutHit::Clear, _))) => {
                panel.request(ClipboardHistoryPanelRequest::Clear);
                true
            }
            Some(Some((ClipboardFlyoutHit::Enable, _))) => {
                panel.request(ClipboardHistoryPanelRequest::Enable);
                true
            }
            Some(Some((ClipboardFlyoutHit::Row(index), snapshot))) => {
                if let Some(entry) = snapshot.entries.get(index) {
                    let target = self.text_target_generation();
                    panel.request(ClipboardHistoryPanelRequest::Paste {
                        id: entry.id,
                        target,
                    });
                    // Hand control back to the application that receives the text.
                    panel.set_open(false);
                    if self
                        .desktop_interactions
                        .send(DesktopInteraction::ToggleLauncher)
                        .is_err()
                    {
                        tracing::debug!(
                            "Shell launcher interaction receiver is no longer available"
                        );
                    }
                }
                true
            }
            Some(Some((ClipboardFlyoutHit::Background, _))) => true,
            // A press elsewhere dismisses the flyout and is handled as usual.
            None => {
                if panel.is_open() {
                    panel.set_open(false);
                    self.request_all_output_frames();
                }
                false
            }
        };
        if consumed {
            self.request_all_output_frames();
        }
        consumed
    }
}
