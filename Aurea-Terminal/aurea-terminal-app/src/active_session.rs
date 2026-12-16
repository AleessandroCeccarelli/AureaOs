// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal application controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Input and geometry entry points for the active tab.
//!
//! Frontends never reach into the session manager: every keystroke, pointer
//! report and resize for the focused tab goes through these methods.

use aurea_terminal_core::{KeyCode, KeyModifiers, TerminalGeometry};
use aurea_terminal_runtime::{TerminalMouseEvent, TerminalRuntime, TerminalRuntimeError};

use crate::AureaTerminalApplication;

impl AureaTerminalApplication {
    /// The runtime of the focused tab, for read-only queries such as modes.
    pub fn active_runtime(&self) -> Option<&TerminalRuntime> {
        self.sessions.active()
    }

    /// Encode a logical key for the focused tab. Returns `false` without a tab.
    pub fn send_key(
        &self,
        key: &KeyCode,
        modifiers: KeyModifiers,
    ) -> Result<bool, TerminalRuntimeError> {
        match self.sessions.active() {
            Some(runtime) => runtime.send_key(key, modifiers).map(|()| true),
            None => Ok(false),
        }
    }

    /// Send committed (composed) text to the focused tab as UTF-8.
    pub fn send_text(&self, text: &str) -> Result<bool, TerminalRuntimeError> {
        match self.sessions.active() {
            Some(runtime) => runtime.send_text(text).map(|()| true),
            None => Ok(false),
        }
    }

    /// Report a pointer event. `Ok(false)` means the application did not ask
    /// for mouse reporting and the frontend should handle the event itself.
    pub fn send_mouse(&self, event: &TerminalMouseEvent) -> Result<bool, TerminalRuntimeError> {
        match self.sessions.active() {
            Some(runtime) => runtime.send_mouse(event),
            None => Ok(false),
        }
    }

    /// Whether the focused tab asked to receive pointer events.
    pub fn mouse_reporting_active(&self) -> bool {
        self.sessions
            .active()
            .is_some_and(TerminalRuntime::mouse_reporting_active)
    }

    /// Forward window focus changes to applications that enabled focus reports.
    pub fn send_focus(&self, focused: bool) -> Result<(), TerminalRuntimeError> {
        match self.sessions.active() {
            Some(runtime) => runtime.send_focus(focused),
            None => Ok(()),
        }
    }

    /// Resize every tab from the exact surface and cell metrics used to draw.
    pub fn resize_to_geometry(
        &mut self,
        geometry: TerminalGeometry,
    ) -> Vec<(
        aurea_terminal_runtime::TerminalSessionId,
        Result<(), TerminalRuntimeError>,
    )> {
        self.size = geometry.terminal_size();
        let ids: Vec<_> = self.sessions.session_ids().collect();
        ids.into_iter()
            .filter_map(|id| {
                self.sessions
                    .get_mut(id)
                    .map(|runtime| (id, runtime.resize_to_geometry(geometry)))
            })
            .collect()
    }
}
