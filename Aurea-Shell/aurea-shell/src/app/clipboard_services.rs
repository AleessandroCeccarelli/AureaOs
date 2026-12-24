// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring for the AureaOS clipboard service and its consumers.

use std::sync::Arc;

use crate::{permission_consent::ShellPermissionConsent, runtime::ShellRuntime};

/// Creates the session clipboard owner and attaches its history and IPC consumers.
///
/// The returned shared service is also transferred to the compositor at startup;
/// the Shell and compositor therefore use one authority.
pub(super) fn attach(
    runtime: &mut ShellRuntime,
    permission_consent: ShellPermissionConsent,
) -> Arc<aurea_clipboard::ClipboardService> {
    let clipboard = Arc::new(aurea_clipboard::ClipboardService::new());
    runtime.attach_clipboard_service(Arc::clone(&clipboard));

    match crate::clipboard_history::ClipboardHistoryPreferencesStore::for_current_user()
        .map_err(|error| error.to_string())
        .and_then(|store| {
            crate::clipboard_history::ClipboardHistorySession::start(
                Arc::clone(&clipboard),
                store,
            )
            .map_err(|error| format!("{error:?}"))
        }) {
        Ok(history) => runtime.attach_clipboard_history(Arc::new(history)),
        Err(error) => eprintln!("AureaOS: Clipboard History unavailable: {error}"),
    }

    match crate::clipboard_ipc::ClipboardIpcSession::start(
        Arc::clone(&clipboard),
        Arc::new(permission_consent),
    ) {
        Ok(session) => runtime.attach_clipboard_ipc(session),
        Err(error) => {
            eprintln!("AureaOS: Clipboard application endpoint unavailable: {error}");
        }
    }

    clipboard
}
