// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Frontend-owned commands: copy, paste, fullscreen and preference changes.

use aurea_terminal_runtime::{TerminalCommandEffect, TerminalFrontendCommand};

use super::{HostRequest, TerminalView};
use crate::overlay::{Overlay, ShortcutsState};

impl TerminalView {
    pub(super) fn handle_effect(&mut self, effect: TerminalCommandEffect) -> HostRequest {
        self.dirty = true;
        match effect {
            TerminalCommandEffect::CloseWindow => HostRequest::Close,
            TerminalCommandEffect::PreferencesChanged => {
                self.apply_visual_preferences();
                HostRequest::None
            }
            TerminalCommandEffect::Frontend(command) => match command {
                TerminalFrontendCommand::Copy => {
                    self.copy_selection();
                    HostRequest::None
                }
                TerminalFrontendCommand::Paste => {
                    self.start_paste();
                    HostRequest::None
                }
                TerminalFrontendCommand::ToggleFullscreen => HostRequest::ToggleFullscreen,
                TerminalFrontendCommand::Find => {
                    self.open_find();
                    HostRequest::None
                }
                TerminalFrontendCommand::NewWindow => HostRequest::NewWindow,
                TerminalFrontendCommand::SelectAll => {
                    self.select_all();
                    HostRequest::None
                }
                TerminalFrontendCommand::ScrollToTop => {
                    self.scroll_to_end(true);
                    HostRequest::None
                }
                TerminalFrontendCommand::ScrollToBottom => {
                    self.scroll_to_end(false);
                    HostRequest::None
                }
                TerminalFrontendCommand::RenameTab => {
                    self.open_rename();
                    HostRequest::None
                }
                TerminalFrontendCommand::ShowShortcuts => {
                    self.overlay = Overlay::Shortcuts(ShortcutsState::new(self.app.shortcuts()));
                    HostRequest::None
                }
                TerminalFrontendCommand::ShowAbout => {
                    self.overlay = Overlay::About;
                    HostRequest::None
                }
                TerminalFrontendCommand::ToggleReadOnly => {
                    self.toggle_read_only();
                    HostRequest::None
                }
            },
            TerminalCommandEffect::ScreenReset(_) => {
                self.app.set_selection(None);
                HostRequest::None
            }
            TerminalCommandEffect::TabActivated(_)
            | TerminalCommandEffect::ScrollbackCleared(_)
            | TerminalCommandEffect::NoActiveTab => HostRequest::None,
        }
    }

    /// Push the font size and colour scheme of the preferences to the painter.
    pub(super) fn apply_visual_preferences(&mut self) {
        self.painter
            .set_color_scheme(self.app.preferences().color_scheme());
        self.dirty = true;
        let points = self.app.preferences().font_size_points();
        match self.painter.set_font_points(points) {
            Ok(_) => self.apply_geometry(),
            Err(error) => self.status = Some(format!("font: {error}")),
        }
    }

    /// Publish the selected text through the standard Wayland data-device.
    pub fn copy_selection(&mut self) {
        self.copy_selection_for_wayland();
        self.status = None;
    }

    /// Request paste through the standard Wayland data-device.
    pub(super) fn start_paste(&mut self) {
        if self.read_only {
            return;
        }
        if !self.request_wayland_paste() {
            self.status = Some(
                "paste: a clipboard transfer is already in progress or no terminal tab is active"
                    .into(),
            );
            self.dirty = true;
        }
    }
}
