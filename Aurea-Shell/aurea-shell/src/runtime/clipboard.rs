// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session ownership for the shared system Clipboard provider.

use super::*;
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
}
