// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Session wiring for the AureaOS clipboard service and its consumers.

use std::sync::Arc;

use crate::runtime::ShellRuntime;

/// Creates the session clipboard owner and attaches its history and IPC consumers.
/// The IPC endpoint receives the already-created session-wide permission broker.
pub(super) fn attach(
    runtime: &mut ShellRuntime,
) -> Arc<aurea_clipboard::ClipboardService> {
    let clipboard = Arc::new(aurea_clipboard::ClipboardService::new());
    runtime.attach_clipboard_service(Arc::clone(&clipboard));

    match crate::clipboard_history::ClipboardHistoryPreferencesStore::for_current_user()
        .map_err(|error| error.to_string())
        .and_then(|store| {
            crate::clipboard_history::ClipboardHistorySession::start(Arc::clone(&clipboard), store)
                .map_err(|error| format!("{error:?}"))
        }) {
        Ok(history) => runtime.attach_clipboard_history(Arc::new(history)),
        Err(error) => eprintln!("AureaOS: Clipboard History unavailable: {error}"),
    }

    match runtime.permission_broker() {
        Some(broker) => match crate::clipboard_ipc::ClipboardIpcSession::start(
            Arc::clone(&clipboard),
            broker,
        ) {
            Ok(session) => runtime.attach_clipboard_ipc(session),
            Err(error) => {
                eprintln!("AureaOS: Clipboard application endpoint unavailable: {error}");
            }
        },
        None => {
            eprintln!(
                "AureaOS: Clipboard application endpoint disabled because the                  session permission broker is unavailable"
            );
        }
    }

    clipboard
}
