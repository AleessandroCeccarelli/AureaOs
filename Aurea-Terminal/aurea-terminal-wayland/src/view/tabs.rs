// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clicks on the tab strip: activate, close and open tabs.

use super::TerminalView;
use crate::chrome::TabHit;

impl TerminalView {
    pub(super) fn click_tab_strip(&mut self, x: f64) {
        let width = u32::from(self.painter.metrics().cell_width);
        let column = (x.max(0.0) as u32 / width) as usize;
        let layout = self.painter.tab_layout(&self.tab_specs(), self.width);
        let result = match layout.hit(column) {
            TabHit::Activate(id) => self
                .app
                .activate_tab(id)
                .map_err(|error| format!("{error}")),
            TabHit::Close(id) => self.app.close_tab(id).map_err(|error| format!("{error}")),
            TabHit::NewTab => self
                .app
                .new_tab()
                .map(|_| ())
                .map_err(|error| format!("{error}")),
            TabHit::Nothing => Ok(()),
        };
        if let Err(message) = result {
            self.status = Some(format!("tabs: {message}"));
        }
        self.dirty = true;
    }
}
