// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer events: mouse reporting, selection and scrolling.

use aurea_terminal_runtime::{TerminalMouseAction, TerminalMouseButton, TerminalMouseEvent};
use aurea_terminal_screen::SelectionPoint;

use super::TerminalView;
use super::geometry::{CONTENT_PAD_X, CONTENT_PAD_Y};
use crate::input::{GridPoint, cell_at};
use crate::links::{link_at, open_link};

/// Linux evdev button codes delivered by wl_pointer.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

fn mouse_button(code: u32) -> Option<TerminalMouseButton> {
    match code {
        BTN_LEFT => Some(TerminalMouseButton::Left),
        BTN_MIDDLE => Some(TerminalMouseButton::Middle),
        BTN_RIGHT => Some(TerminalMouseButton::Right),
        _ => None,
    }
}

impl TerminalView {
    pub(super) fn visible_cell(&self, x: f64, y: f64) -> GridPoint {
        let metrics = self.painter.metrics();
        let k = f64::from(self.scale);
        cell_at(
            (x - f64::from(CONTENT_PAD_X)) * k,
            (y - f64::from(self.painter.strip_height() + CONTENT_PAD_Y)) * k,
            metrics.cell_width,
            metrics.cell_height,
            self.columns,
            self.rows,
        )
    }

    fn history_point(&self, cell: GridPoint) -> SelectionPoint {
        SelectionPoint::new(self.first_visible_row() + cell.row, cell.column)
    }

    /// Open the URL under `cell` (Ctrl+click); true when there was one.
    fn open_link_at(&mut self, cell: GridPoint) -> bool {
        let Some(snapshot) = self.app.active_render_snapshot() else {
            return false;
        };
        let row = self.first_visible_row() + cell.row;
        let Some(link) = snapshot
            .row(row)
            .and_then(|row| link_at(row.cells(), cell.column))
        else {
            return false;
        };
        if let Err(error) = open_link(&link.url) {
            self.status = Some(format!("open link: {error}"));
        }
        self.dirty = true;
        true
    }

    /// Shift lets the user select text even while an application tracks the mouse.
    fn application_owns_pointer(&self) -> bool {
        self.app.mouse_reporting_active() && !self.modifiers.shift && !self.read_only
    }

    fn report_mouse(
        &mut self,
        action: TerminalMouseAction,
        button: TerminalMouseButton,
        cell: GridPoint,
    ) -> bool {
        let event = TerminalMouseEvent {
            action,
            button,
            column: cell.column as u16,
            row: cell.row as u16,
            modifiers: self.modifiers,
        };
        match self.app.send_mouse(&event) {
            Ok(sent) => sent,
            Err(error) => {
                self.status = Some(format!("{error}"));
                false
            }
        }
    }

    pub fn pointer_moved(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        self.update_caption_hover();
        self.refresh_link_hover();
        if self.dropdown.is_some() {
            self.dropdown_hover(x, y);
            return;
        }
        let cell = self.visible_cell(x, y);
        if self.application_owns_pointer() {
            let button = if self.drag.is_active() {
                TerminalMouseButton::Left
            } else {
                TerminalMouseButton::None
            };
            self.report_mouse(TerminalMouseAction::Motion, button, cell);
            return;
        }
        if !self.drag.is_active() {
            return;
        }
        // Dragging past the top or bottom edge scrolls so a selection can
        // span far more than one screen.
        if y < f64::from(self.painter.strip_height()) {
            self.scroll_rows(-1);
        } else if y > f64::from(self.height) {
            self.scroll_rows(1);
        }
        let Some(id) = self.app.active_session_id() else {
            return;
        };
        if let Some(selection) = self.app.selection(id)
            && let Some(extended) = self.drag.drag(selection, self.history_point(cell))
        {
            self.app.set_selection(Some(extended));
            self.dirty = true;
        }
    }

    pub fn pointer_button(&mut self, time_ms: u32, code: u32, pressed: bool) {
        let Some(button) = mouse_button(code) else {
            return;
        };
        let (x, y) = self.pointer;
        if button == TerminalMouseButton::Left && self.frame_button(time_ms, pressed) {
            return;
        }
        if self.dropdown.is_some() {
            if pressed && button == TerminalMouseButton::Left && !self.dropdown_click(x, y) {
                self.pointer_button(time_ms, code, pressed);
            } else if pressed {
                // Any other button dismisses the menu without acting on it.
                self.close_dropdown();
            }
            return;
        }
        if y < f64::from(self.painter.strip_height()) {
            if pressed && button == TerminalMouseButton::Left {
                self.click_chrome(x, y, time_ms);
            }
            return;
        }
        let cell = self.visible_cell(x, y);
        if pressed
            && button == TerminalMouseButton::Left
            && self.modifiers.control
            && self.open_link_at(cell)
        {
            return;
        }
        if self.application_owns_pointer() {
            let action = if pressed {
                TerminalMouseAction::Press
            } else {
                TerminalMouseAction::Release
            };
            self.report_mouse(action, button, cell);
            return;
        }
        match (button, pressed) {
            (TerminalMouseButton::Left, true) => {
                let clicks = self.clicks.press(time_ms, cell.row, cell.column);
                let point = self.history_point(cell);
                if let Some(runtime) = self.app.active_runtime() {
                    let start = self.drag.press(runtime.screen(), point, clicks);
                    self.app.set_selection(Some(start.selection));
                    self.dirty = true;
                }
            }
            (TerminalMouseButton::Left, false) => {
                if self.drag.release() && self.app.preferences().copy_on_select() {
                    self.copy_selection();
                }
            }
            (TerminalMouseButton::Right, true) => self.open_context_menu(x, y),
            _ => {}
        }
    }

    /// Scroll by whole rows: positive moves toward newer output.
    fn scroll_rows(&mut self, rows: isize) {
        let (Some(id), Some(total)) = (self.app.active_session_id(), self.app.active_total_rows())
        else {
            return;
        };
        if rows == 0 {
            return;
        }
        // The controller scrolls up for negative rows and down for positive.
        self.app
            .scroll_viewport(id, rows, total, usize::from(self.rows));
        self.dirty = true;
    }

    /// Wheel or touchpad scroll. `pixels` is continuous, `value120` discrete.
    pub fn pointer_axis(&mut self, pixels: f64, value120: i32) {
        let (x, y) = self.pointer;
        let cell = self.visible_cell(x, y);
        if self.application_owns_pointer() {
            let notches = if value120 != 0 {
                value120
            } else {
                (pixels.signum() * 120.0) as i32
            };
            let button = if notches < 0 {
                TerminalMouseButton::WheelUp
            } else {
                TerminalMouseButton::WheelDown
            };
            if notches != 0 {
                self.report_mouse(TerminalMouseAction::Press, button, cell);
            }
            return;
        }
        let rows = if value120 != 0 {
            self.wheel.push_notches(value120)
        } else {
            self.wheel.push_pixels(
                pixels * f64::from(self.scale),
                self.painter.metrics().cell_height,
            )
        };
        self.scroll_rows(rows);
    }
}
