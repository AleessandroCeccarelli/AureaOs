// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clicks on the chrome: menu row and tab row.

use super::TerminalView;
use crate::chrome::{CHROME_ROW_PX, MenuHit, MenuLayout, TabHit};

impl TerminalView {
    pub(super) fn click_chrome(&mut self, x: f64, y: f64) {
        let column = (x.max(0.0) as u32 / u32::from(self.painter.metrics().cell_width)) as usize;
        let result = if y < f64::from(CHROME_ROW_PX) {
            match MenuLayout::compute().hit(column) {
                MenuHit::NewTab => self.app.new_tab().map(|_| ()).map_err(|e| format!("{e}")),
                MenuHit::Group(_) | MenuHit::Nothing => Ok(()),
            }
        } else {
            let layout = self.painter.tab_layout(&self.tab_specs(), self.width);
            match layout.hit(column) {
                TabHit::Activate(id) => self.app.activate_tab(id).map_err(|e| format!("{e}")),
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
