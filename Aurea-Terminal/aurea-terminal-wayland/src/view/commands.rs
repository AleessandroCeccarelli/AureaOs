// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Frontend-owned commands: copy, paste, fullscreen and preference changes.

use aurea_desktop_api::clipboard::ClipboardError;
use aurea_terminal_runtime::{TerminalCommandEffect, TerminalFrontendCommand};

use super::{HostRequest, TerminalView};

impl TerminalView {
    pub(super) fn handle_effect(&mut self, effect: TerminalCommandEffect) -> HostRequest {
        self.dirty = true;
        match effect {
            TerminalCommandEffect::CloseWindow => HostRequest::Close,
            TerminalCommandEffect::PreferencesChanged => {
                self.apply_font_preference();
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
                // The find bar is part of the window chrome stage.
                TerminalFrontendCommand::Find => HostRequest::None,
            },
            TerminalCommandEffect::TabActivated(_)
            | TerminalCommandEffect::ScrollbackCleared(_)
            | TerminalCommandEffect::NoActiveTab => HostRequest::None,
        }
    }

    fn apply_font_preference(&mut self) {
        let points = self.app.preferences().font_size_points();
        match self.painter.set_font_points(points) {
            Ok(_) => self.apply_geometry(),
            Err(error) => self.status = Some(format!("font: {error}")),
        }
    }

    /// Copy the selection, including scrollback beyond the visible screen.
    pub fn copy_selection(&mut self) {
        if !self.app.has_clipboard_capability() {
            // Only an explicitly standalone launch may use Wayland directly.
            // If AureaOS injected its system capability, even an unavailable
            // provider must not be bypassed through a second transport.
            self.copy_selection_for_wayland();
            self.status = None;
            return;
        }
        match self.app.copy_selection(true) {
            Ok(_) => self.status = None,
            Err(error) => self.status = Some(format!("copy: {error:?}")),
        }
    }

    pub(super) fn start_paste(&mut self) {
        if self.paste.is_some() {
            self.status = Some("paste: a clipboard transfer is already in progress".into());
            self.dirty = true;
            return;
        }
        if !self.app.has_clipboard_capability() {
            if !self.request_wayland_paste() {
                self.status = Some(
                    "paste: a clipboard transfer is already in progress or no terminal tab is active".into(),
                );
                self.dirty = true;
            }
            return;
        }
        let request = match self.app.request_paste() {
            Ok(request) => request,
            Err(error) => {
                self.status = Some(format!("paste: {error:?}"));
                return;
            }
        };
        match request.collect_on_worker() {
            Ok(receiver) => self.paste = Some(receiver),
            Err(error) => self.status = Some(format!("paste: {error:?}")),
        }
    }

    pub(super) fn poll_paste(&mut self) {
        let Some(receiver) = &self.paste else { return };
        match receiver.try_recv() {
            Ok(Ok(payload)) => {
                self.paste = None;
                if let Err(error) = self.app.deliver_paste(payload) {
                    self.status = Some(format!("paste: {error:?}"));
                }
            }
            Ok(Err(error)) => {
                self.paste = None;
                self.status = Some(format!("paste: {error:?}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.paste = None,
        }
    }
}
