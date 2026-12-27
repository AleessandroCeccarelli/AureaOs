// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Projects the session history into the Launcher flyout's snapshot:
//! filtered by the search text, pinned entries first.

use aurea_desktop_api::clipboard::ClipboardHistoryEntryId;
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
        let service = session.service();
        service
            .search_history(&panel.search_query(), CLIPBOARD_PANEL_MAX_ENTRIES)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|entry| {
                let pinned = service.is_history_pinned(entry.id);
                entry.text_preview.map(|text| (entry.id, text, pinned))
            })
            .collect::<Vec<(ClipboardHistoryEntryId, String, bool)>>()
    } else {
        Vec::new()
    };
    panel.publish_with_pins(enabled, entries);
}

#[cfg(test)]
#[path = "../../tests/unit/clipboard_history_panel_projection_tests.rs"]
mod tests;
