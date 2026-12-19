// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Projects the session history into the Launcher flyout's snapshot.

use aurea_desktop_api::clipboard::{ClipboardHistoryEntryId, ClipboardHistoryQuery};
use aurea_desktop_api::desktop_interaction::{
    CLIPBOARD_PANEL_MAX_ENTRIES, ClipboardHistoryPanelController,
};

use super::ClipboardHistorySession;

/// Publishes the current history (text previews only) to the compositor.
pub fn publish_snapshot(
    session: &ClipboardHistorySession,
    panel: &ClipboardHistoryPanelController,
) {
    let enabled = session.enabled();
    let entries = if enabled {
        session
            .service()
            .history(ClipboardHistoryQuery {
                before: None,
                limit: CLIPBOARD_PANEL_MAX_ENTRIES as u16,
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(|entry| entry.text_preview.map(|text| (entry.id, text)))
            .collect::<Vec<(ClipboardHistoryEntryId, String)>>()
    } else {
        Vec::new()
    };
    panel.publish(enabled, entries);
}

#[cfg(test)]
#[path = "../../tests/unit/clipboard_history_panel_projection_tests.rs"]
mod tests;
