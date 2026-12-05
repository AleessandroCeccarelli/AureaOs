// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned desktop-entry data captured for one render frame.

use aurea_desktop_api::desktop::{DesktopItem, DesktopManager, DesktopTrashState};

/// Immutable, frame-owned copy of the desktop entries.
///
/// This is deliberately separate from the compositor's small Copy snapshot
/// for desktop appearance and wallpaper state. The item collection owns its
/// data so a render frame never borrows the mutable model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopItemsSnapshot {
    items: Vec<DesktopItem>,
    trash_state: DesktopTrashState,
    selected_item_id: Option<String>,
}

impl DesktopItemsSnapshot {
    /// Captures the current desktop entries in their model-defined visual order.
    pub fn capture(manager: &DesktopManager) -> Self {
        Self {
            items: manager.items().to_vec(),
            trash_state: manager.trash_state(),
            selected_item_id: None,
        }
    }

    /// Returns the immutable entries in their captured order.
    pub fn items(&self) -> &[DesktopItem] {
        &self.items
    }

    /// Adds the shell-owned selection to this immutable frame snapshot.
    pub fn with_selected_item(mut self, item_id: Option<String>) -> Self {
        self.selected_item_id = item_id;
        self
    }

    /// Returns whether the supplied desktop item is selected in this frame.
    pub fn is_selected(&self, item_id: &aurea_desktop_api::desktop::DesktopItemId) -> bool {
        self.selected_item_id.as_deref() == Some(item_id.as_str())
    }

    /// Returns the selected item identifier captured for this frame.
    pub fn selected_item_id(&self) -> Option<&str> {
        self.selected_item_id.as_deref()
    }

    /// Returns the Trash state captured from the shared desktop model.
    pub const fn trash_state(&self) -> DesktopTrashState {
        self.trash_state
    }

    /// Returns the number of captured desktop entries.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns whether the captured desktop contains no entries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

