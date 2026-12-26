// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Frontend-owned commands that act on the view itself: select all, jump to
//! the ends of the history and the read-only lock.

use aurea_terminal_screen::{SelectionPoint, TerminalSelection};

use super::TerminalView;
use crate::chrome::CHROME_HEIGHT;
use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;

/// Distance of the read-only mark from the window edge and the chrome.
const BADGE_MARGIN: u32 = 16;

impl TerminalView {
    /// Select the whole history of the active tab, scrollback included.
    pub(super) fn select_all(&mut self) {
        let Some(total) = self.app.active_total_rows() else {
            return;
        };
        let last = usize::from(self.columns).saturating_sub(1);
        self.app.set_selection(Some(TerminalSelection::new(
            SelectionPoint::new(0, 0),
            SelectionPoint::new(total.saturating_sub(1), last),
        )));
        self.dirty = true;
    }

    /// Show the oldest retained row (`top`) or return to live output.
    pub(super) fn scroll_to_end(&mut self, top: bool) {
        let (Some(id), Some(total)) = (self.app.active_session_id(), self.app.active_total_rows())
        else {
            return;
        };
        let rows = if top {
            -(total as isize)
        } else {
            isize::MAX / 2
        };
        self.app
            .scroll_viewport(id, rows, total, usize::from(self.rows));
        self.dirty = true;
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub(super) fn toggle_read_only(&mut self) {
        self.read_only = !self.read_only;
        self.cancel_wayland_paste_request();
        self.dirty = true;
    }

    /// Directory a new window should start in: that of the active tab.
    pub fn active_working_directory(&self) -> Option<std::path::PathBuf> {
        self.app.active_working_directory()
    }

    pub(super) fn paint_read_only_mark(&mut self, bytes: &mut [u8]) {
        if self.read_only {
            let corner = (self.width.saturating_sub(BADGE_MARGIN), CHROME_HEIGHT + 8);
            self.painter.paint_badge(
                bytes,
                self.width * self.scale,
                text(T::ReadOnlyNotice),
                corner,
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_frontend_actions_tests.rs"]
mod tests;
