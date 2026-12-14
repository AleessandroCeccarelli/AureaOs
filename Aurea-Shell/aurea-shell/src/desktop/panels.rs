// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! State for transient desktop presentation surfaces.

use aurea_desktop_api::desktop_interaction::DesktopPosition;

/// A transient desktop surface requested by an input or shell action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopPanel {
    Overview,
    AppExpose,
    SnapLayouts,
    ContextMenu,
    SystemSettings,
    PowerConfirmation,
    EmojiPicker,
    /// Dock-anchored recent clipboard items; never a standalone application window.
    ClipboardHistory,
    /// Confirmation surface for clearing the clipboard history.
    ClipboardHistoryClearConfirmation,
}

/// Tracks which transient desktop surface is currently requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DesktopPanelState {
    active: Option<DesktopPanel>,
    context_menu_position: Option<DesktopPosition>,
}

impl DesktopPanelState {
    /// Returns the active transient surface, if any.
    pub fn active(&self) -> Option<DesktopPanel> {
        self.active
    }

    /// Opens the Dock-anchored clipboard history panel.
    pub fn show_clipboard_history(&mut self) {
        self.show(DesktopPanel::ClipboardHistory);
    }

    /// Requests explicit confirmation before clearing retained clipboard items.
    pub fn confirm_clipboard_history_clear(&mut self) {
        if self.active == Some(DesktopPanel::ClipboardHistory) {
            self.active = Some(DesktopPanel::ClipboardHistoryClearConfirmation);
        }
    }

    /// Returns to the history list after cancelling its clear confirmation.
    pub fn cancel_clipboard_history_clear(&mut self) {
        if self.active == Some(DesktopPanel::ClipboardHistoryClearConfirmation) {
            self.active = Some(DesktopPanel::ClipboardHistory);
        }
    }

    /// Opens a transient surface, replacing any other active surface.
    pub fn show(&mut self, panel: DesktopPanel) {
        self.active = Some(panel);
        if panel != DesktopPanel::ContextMenu {
            self.context_menu_position = None;
        }
    }

    /// Opens the desktop context menu at the pointer's logical position.
    pub fn show_context_menu(&mut self, position: DesktopPosition) {
        self.active = Some(DesktopPanel::ContextMenu);
        self.context_menu_position = Some(position);
    }

    /// Returns the position requested for the active context menu.
    pub fn context_menu_position(&self) -> Option<DesktopPosition> {
        self.context_menu_position
    }

    /// Closes the context menu without dismissing another active panel.
    pub fn close_context_menu(&mut self) -> bool {
        if self.active != Some(DesktopPanel::ContextMenu) {
            return false;
        }
        self.close();
        true
    }

    /// Closes the active transient surface.
    pub fn close(&mut self) {
        self.active = None;
        self.context_menu_position = None;
    }

    /// Reports whether a transient surface is currently requested.
    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }
}
