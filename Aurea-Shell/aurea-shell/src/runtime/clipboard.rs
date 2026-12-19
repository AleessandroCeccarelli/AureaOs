// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session ownership for the shared system Clipboard provider.

use super::*;
use crate::clipboard_ipc::ClipboardIpcSession;
use aurea_clipboard::ClipboardService;

impl ShellRuntime {
    /// Attaches the one Clipboard provider owned by this desktop session.
    pub(crate) fn attach_clipboard_service(&mut self, service: Arc<ClipboardService>) {
        self.clipboard_service = Some(service);
    }

    /// Returns a trusted in-process handle for compositor/session composition.
    pub fn clipboard_service(&self) -> Option<Arc<ClipboardService>> {
        self.clipboard_service.as_ref().map(Arc::clone)
    }

    /// Keeps the application-facing Clipboard endpoint alive with the session.
    pub(crate) fn attach_clipboard_ipc(&mut self, session: ClipboardIpcSession) {
        self.clipboard_ipc = Some(session);
    }

    /// Keeps Clipboard History alive and reachable for settings and `Win+V`.
    pub(crate) fn attach_clipboard_history(
        &mut self,
        history: std::sync::Arc<crate::clipboard_history::ClipboardHistorySession>,
    ) {
        self.clipboard_history = Some(history);
    }

    /// The session's Clipboard History, when it started.
    pub fn clipboard_history(
        &self,
    ) -> Option<std::sync::Arc<crate::clipboard_history::ClipboardHistorySession>> {
        self.clipboard_history.as_ref().map(std::sync::Arc::clone)
    }
}
