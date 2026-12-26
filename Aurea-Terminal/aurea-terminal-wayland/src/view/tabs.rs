// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clicks on the chrome: menu row and tab row.

use super::TerminalView;
use crate::chrome::{CHROME_ROW_PX, MenuHit, TabHit};
use crate::input::ClickCount;

impl TerminalView {
    pub(super) fn click_chrome(&mut self, x: f64, y: f64, time_ms: u32) {
        let x = x as f32;
        let result = if y < f64::from(CHROME_ROW_PX) {
            match self.painter.menu_layout().hit(x) {
                MenuHit::NewTab => self.app.new_tab().map(|_| ()).map_err(|e| format!("{e}")),
                MenuHit::Group(group) => {
                    self.toggle_dropdown(group);
                    Ok(())
                }
                MenuHit::Nothing => Ok(()),
            }
        } else {
            let layout = self.painter.tab_layout(&self.tab_specs(), self.width);
            match layout.hit(x) {
                TabHit::Activate(id) => {
                    let index = self
                        .app
                        .tab_snapshots()
                        .iter()
                        .position(|tab| tab.id == id)
                        .unwrap_or(0);
                    let double = self.tab_clicks.press(time_ms, index, 0) == ClickCount::Double;
                    let activated = self.app.activate_tab(id).map_err(|e| format!("{e}"));
                    if double && activated.is_ok() {
                        self.open_rename();
                    }
                    activated
                }
                TabHit::Close(id) => self.app.close_tab(id).map_err(|e| format!("{e}")),
                TabHit::Nothing => Ok(()),
            }
        };
        if let Err(message) = result {
            self.status = Some(format!("tabs: {message}"));
        }
        self.dirty = true;
    }
}

impl TerminalView {
    /// Forget the names of tabs that no longer exist.
    pub(super) fn prune_custom_titles(&mut self) {
        if self.custom_titles.is_empty() {
            return;
        }
        let live: std::collections::HashSet<_> = self
            .app
            .tab_snapshots()
            .into_iter()
            .map(|tab| tab.id)
            .collect();
        self.custom_titles.retain(|id, _| live.contains(id));
    }
}
