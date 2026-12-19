// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard control of the Launcher clipboard-history flyout.
//!
//! Up/Down move the selection, Enter pastes (or activates the selected
//! button), Delete removes the selected entry and Escape closes the flyout
//! first. Every other key keeps flowing to the Launcher search.

use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelRequest, ClipboardPanelHighlight,
};

use super::AureaCompositor;

const KEY_ESCAPE: u32 = 0xff1b;
const KEY_RETURN: u32 = 0xff0d;
const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_UP: u32 = 0xff52;
const KEY_DOWN: u32 = 0xff54;
const KEY_DELETE: u32 = 0xffff;

impl AureaCompositor {
    /// Returns `true` when the flyout consumed the key press.
    pub(crate) fn handle_clipboard_flyout_key(&mut self, keysym: u32, plain: bool) -> bool {
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        if !plain || !panel.is_open() {
            return false;
        }
        match keysym {
            KEY_ESCAPE => panel.set_open(false),
            KEY_UP => panel.move_highlight(-1),
            KEY_DOWN => panel.move_highlight(1),
            KEY_RETURN | KEY_KP_ENTER => match panel.snapshot().highlight {
                Some(ClipboardPanelHighlight::Row(_)) => {
                    if let Some(id) = panel.highlighted_entry() {
                        self.paste_clipboard_history_entry(id);
                    }
                }
                Some(ClipboardPanelHighlight::Clear) => {
                    panel.request(ClipboardHistoryPanelRequest::Clear);
                }
                Some(ClipboardPanelHighlight::Enable) => {
                    panel.request(ClipboardHistoryPanelRequest::Enable);
                }
                None => return false,
            },
            KEY_DELETE => match panel.highlighted_entry() {
                Some(id) => panel.request(ClipboardHistoryPanelRequest::Remove(id)),
                None => return false,
            },
            _ => return false,
        }
        self.request_all_output_frames();
        true
    }
}
