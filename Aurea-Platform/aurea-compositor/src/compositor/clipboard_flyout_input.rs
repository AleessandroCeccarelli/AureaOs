// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling for the Launcher clipboard-history flyout.

use aurea_desktop_api::desktop_interaction::clipboard_history_layout::{
    ClipboardFlyoutHit, flyout_rect, hit_test, toggle_rect,
};
use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelRequest, ClipboardPanelHighlight, DesktopInteraction,
};
use super::pointer_location::PointerLocation;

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

    /// Resolves what lies under `location` while the Launcher is shown.
    fn clipboard_flyout_target(
        &self,
        location: PointerLocation,
        launcher_progress: f32,
    ) -> Option<FlyoutTarget> {
        let style = self.dock_presentation.style();
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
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
                let output_size = (size.width as f32, size.height as f32);
                let presentation = style.presentation(output_size, true)?;
                let launcher =
                    presentation.launcher_panel_rect_at_progress(output_size, launcher_progress)?;
                let point = (
                    (location.x - origin.x as f64) as f32,
                    (location.y - origin.y as f64) as f32,
                );
                if toggle_rect(launcher).contains(point) {
                    return Some(FlyoutTarget::Toggle);
                }
                if !panel.is_open() {
                    return None;
                }
                let flyout = flyout_rect(launcher, output_size)?;
                let snapshot = panel.snapshot();
                hit_test(flyout, point, snapshot.enabled, snapshot.entries.len())
                    .map(FlyoutTarget::Flyout)
            })
    }

    /// Follows the pointer over the open flyout so hovered controls light up.
    pub(crate) fn update_clipboard_flyout_hover(&mut self, location: PointerLocation) {
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        if !panel.is_open() {
            return;
        }
        let progress = self
            .dock_presentation
            .launcher_presentation(std::time::Instant::now())
            .progress;
        let highlight = match self.clipboard_flyout_target(location, progress) {
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Row(index))) => {
                Some(ClipboardPanelHighlight::Row(index))
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Clear)) => {
                Some(ClipboardPanelHighlight::Clear)
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Enable)) => {
                Some(ClipboardPanelHighlight::Enable)
            }
            _ => None,
        };
        if panel.set_highlight(highlight) {
            self.request_all_output_frames();
        }
    }

    /// Handles a primary press against the flyout toggle or the open flyout.
    ///
    /// Returns `true` when the press was consumed. Must only be called while
    /// the Launcher is visible; `progress` is its sampled transition.
    pub(crate) fn handle_clipboard_flyout_press(
        &mut self,
        location: PointerLocation,
        launcher_progress: f32,
    ) -> bool {
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        let consumed = match self.clipboard_flyout_target(location, launcher_progress) {
            Some(FlyoutTarget::Toggle) => {
                panel.toggle();
                true
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Clear)) => {
                panel.request(ClipboardHistoryPanelRequest::Clear);
                true
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Enable)) => {
                panel.request(ClipboardHistoryPanelRequest::Enable);
                true
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Row(index))) => {
                let entry = panel.snapshot().entries.get(index).map(|entry| entry.id);
                if let Some(id) = entry {
                    self.paste_clipboard_history_entry(id);
                }
                true
            }
            Some(FlyoutTarget::Flyout(ClipboardFlyoutHit::Background)) => true,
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

    /// Pastes one entry into the focused text target, then hands control back
    /// to the application by closing the flyout and the Launcher.
    pub(super) fn paste_clipboard_history_entry(
        &mut self,
        id: aurea_desktop_api::clipboard::ClipboardHistoryEntryId,
    ) {
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        let target = self.text_target_generation();
        panel.request(ClipboardHistoryPanelRequest::Paste { id, target });
        panel.set_open(false);
        if self
            .desktop_interactions
            .send(DesktopInteraction::ToggleLauncher)
            .is_err()
        {
            tracing::debug!("Shell launcher interaction receiver is no longer available");
        }
    }
}

/// What the pointer is over while the Launcher is shown.
enum FlyoutTarget {
    Toggle,
    Flyout(ClipboardFlyoutHit),
}
