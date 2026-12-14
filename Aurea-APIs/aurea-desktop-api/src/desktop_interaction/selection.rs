// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared desktop-item selection projection.

/// Shared, thread-safe selection state sampled by compositor render frames.
///
/// The interaction sender publishes selection changes immediately, and the
/// shell mirrors them into its desktop state. The compositor reads an owned
/// snapshot so rendering never holds the lock during GPU preparation.
#[derive(Debug, Clone, Default)]
pub struct DesktopSelectionController {
    selected_item_id: std::sync::Arc<std::sync::RwLock<Option<String>>>,
}

impl DesktopSelectionController {
    /// Publishes the selected desktop item, or clears selection with None.
    pub fn set_selected_item(&self, item_id: Option<String>) {
        *self
            .selected_item_id
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item_id;
    }

    /// Returns an owned selection snapshot without exposing the lock.
    pub fn selected_item(&self) -> Option<String> {
        self.selected_item_id
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
