// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Serves the Launcher's clipboard-history flyout.

use super::*;
use crate::clipboard_history::{entry_text, publish_as_selection, publish_snapshot};
use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelController, ClipboardHistoryPanelRequest,
};

const MAX_PENDING_HISTORY_PASTES: usize = 4;

impl ShellRuntime {
    /// Connects the flyout controller shared with the compositor.
    pub(crate) fn attach_clipboard_history_panel(
        &mut self,
        controller: ClipboardHistoryPanelController,
    ) {
        self.clipboard_panel = Some(controller);
        self.refresh_clipboard_panel();
    }

    fn refresh_clipboard_panel(&self) {
        if let (Some(history), Some(panel)) = (&self.clipboard_history, &self.clipboard_panel) {
            publish_snapshot(history, panel);
        }
    }

    /// Drains flyout requests and settles pending insertions.
    pub(super) fn poll_clipboard_history_panel(&mut self) {
        self.settle_history_pastes();
        let (Some(history), Some(panel)) =
            (self.clipboard_history.clone(), self.clipboard_panel.clone())
        else {
            return;
        };
        let requests = panel.take_requests();
        if requests.is_empty() {
            return;
        }
        for request in requests {
            match request {
                ClipboardHistoryPanelRequest::Refresh | ClipboardHistoryPanelRequest::Search => {}
                ClipboardHistoryPanelRequest::TogglePin(id) => {
                    if let Err(error) = history.toggle_pin(id) {
                        eprintln!("AureaOS: clipboard history pin could not change: {error}");
                    }
                }
                ClipboardHistoryPanelRequest::Clear => {
                    if let Err(error) = history.clear_unpinned() {
                        eprintln!("AureaOS: clipboard history could not be cleared: {error}");
                    }
                }
                ClipboardHistoryPanelRequest::Remove(id) => {
                    if let Err(error) = history.forget(id) {
                        eprintln!("AureaOS: clipboard history entry could not be removed: {error}");
                    }
                }
                ClipboardHistoryPanelRequest::Disable => {
                    if let Err(error) = history.set_enabled(false) {
                        eprintln!("AureaOS: clipboard history could not be disabled: {error}");
                    }
                }
                ClipboardHistoryPanelRequest::Enable => {
                    if let Err(error) = history.set_enabled(true) {
                        eprintln!("AureaOS: clipboard history could not be enabled: {error}");
                    }
                }
                ClipboardHistoryPanelRequest::Paste { id, target } => {
                    let text = match entry_text(&history, id) {
                        Ok(text) => text,
                        Err(error) => {
                            eprintln!("AureaOS: clipboard history entry unavailable: {error:?}");
                            continue;
                        }
                    };
                    // The live selection also serves Ctrl+V in clients without
                    // a text-input object (for example the Terminal).
                    if let Err(error) = publish_as_selection(&history, &text) {
                        eprintln!("AureaOS: clipboard selection could not be set: {error:?}");
                    }
                    self.submit_history_paste(text, target);
                }
            }
        }
        publish_snapshot(&history, &panel);
    }

    fn submit_history_paste(
        &mut self,
        text: String,
        target: aurea_desktop_api::text_services::TextTargetGeneration,
    ) {
        let Some(controller) = self.text_insertion_controller.clone() else {
            return;
        };
        if self.pending_history_pastes.len() >= MAX_PENDING_HISTORY_PASTES {
            return;
        }
        // Insertion is best-effort: a target without a text-input object is
        // already served by the selection published above.
        if let Ok(request) = TextInsertionRequest::new(text)
            && let Ok(response) = controller.submit(request, target)
        {
            self.pending_history_pastes
                .push_back((Instant::now(), response));
        }
    }

    fn settle_history_pastes(&mut self) {
        let mut pending = VecDeque::new();
        while let Some((submitted_at, response)) = self.pending_history_pastes.pop_front() {
            if submitted_at.elapsed() >= Duration::from_secs(2) {
                continue;
            }
            if matches!(response.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                pending.push_back((submitted_at, response));
            }
        }
        self.pending_history_pastes = pending;
    }
}
