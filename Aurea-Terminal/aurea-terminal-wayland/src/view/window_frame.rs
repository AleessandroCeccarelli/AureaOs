// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-side window frame: window controls, move, resize and rounded
//! corners, active only when the compositor draws no decoration.

use super::{HostRequest, TerminalView};
use crate::chrome::{
    CHROME_ROW_PX, CaptionButton, CaptionInteraction, CaptionLayout, FrameState, MenuHit,
    RESIZE_BORDER, ResizeEdge, TabHit, edge_at, round_corners,
};
use crate::input::ClickCount;

/// The pointer shape the host should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerCursor {
    Default,
    Link,
    Resize(ResizeEdge),
}

impl TerminalView {
    /// The compositor changed how the window is decorated or its state.
    pub fn set_frame_state(&mut self, state: FrameState) {
        if state != self.frame {
            self.frame = state;
            self.caption_pressed = None;
            self.dirty = true;
        }
    }

    pub fn frame_state(&self) -> FrameState {
        self.frame
    }

    /// The pointer left the window.
    pub fn pointer_left(&mut self) {
        if self.caption_hover.take().is_some() {
            self.dirty = true;
        }
    }

    /// Hand the pending window request to the host.
    pub fn take_request(&mut self) -> HostRequest {
        std::mem::replace(&mut self.pending_request, HostRequest::None)
    }

    pub fn pointer_cursor(&self) -> PointerCursor {
        if let Some(edge) = self.edge_under_pointer() {
            PointerCursor::Resize(edge)
        } else if self.pointer_over_link() {
            PointerCursor::Link
        } else {
            PointerCursor::Default
        }
    }

    fn edge_under_pointer(&self) -> Option<ResizeEdge> {
        if !self.frame.resizable_by_edge() {
            return None;
        }
        edge_at(
            self.pointer,
            (f64::from(self.width), f64::from(self.height)),
            RESIZE_BORDER,
        )
    }

    fn caption_under_pointer(&self) -> Option<CaptionButton> {
        if !self.frame.shows_caption() {
            return None;
        }
        let (x, y) = self.pointer;
        CaptionLayout::compute(self.width).hit(x as f32, y as f32)
    }

    pub(super) fn update_caption_hover(&mut self) {
        let hovered = self.caption_under_pointer();
        if hovered != self.caption_hover {
            self.caption_hover = hovered;
            self.dirty = true;
        }
    }

    /// Handle a left button event that belongs to the frame; true when consumed.
    pub(super) fn frame_button(&mut self, time_ms: u32, pressed: bool) -> bool {
        if self.dropdown.is_some() {
            return false;
        }
        if !pressed {
            let Some(down) = self.caption_pressed.take() else {
                return false;
            };
            self.dirty = true;
            if self.caption_under_pointer() == Some(down) {
                self.pending_request = match down {
                    CaptionButton::Minimize => HostRequest::Minimize,
                    CaptionButton::Maximize => HostRequest::ToggleMaximize,
                    CaptionButton::Close => HostRequest::Close,
                };
            }
            return true;
        }
        if let Some(edge) = self.edge_under_pointer() {
            self.pending_request = HostRequest::Resize(edge);
            return true;
        }
        if let Some(button) = self.caption_under_pointer() {
            self.caption_pressed = Some(button);
            self.dirty = true;
            return true;
        }
        if self.frame.drags_from_chrome() && self.empty_chrome_under_pointer() {
            self.pending_request = if self.clicks.press(time_ms, 0, 0) == ClickCount::Double {
                HostRequest::ToggleMaximize
            } else {
                HostRequest::Move
            };
            return true;
        }
        false
    }

    /// Chrome area that carries no menu, tab or button.
    fn empty_chrome_under_pointer(&self) -> bool {
        let (x, y) = self.pointer;
        if y >= f64::from(self.painter.strip_height()) {
            return false;
        }
        let x = x as f32;
        if y < f64::from(CHROME_ROW_PX) {
            matches!(self.painter.menu_layout().hit(x), MenuHit::Nothing)
        } else {
            let layout = self.painter.tab_layout(&self.tab_specs(), self.width);
            matches!(layout.hit(x), TabHit::Nothing)
        }
    }

    /// Window controls and rounded corners over a finished frame.
    pub(super) fn paint_window_frame(&mut self, bytes: &mut [u8]) {
        let size = self.pixel_size();
        if self.frame.shows_caption() {
            let interaction = CaptionInteraction {
                hovered: self.caption_hover,
                pressed: self.caption_pressed,
                maximized: self.frame.maximized,
            };
            self.painter.paint_caption(bytes, size.0, interaction);
        }
        if self.frame.rounded() {
            round_corners(bytes, size, crate::theme::window_radius_px() * self.scale);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_window_frame_tests.rs"]
mod tests;
