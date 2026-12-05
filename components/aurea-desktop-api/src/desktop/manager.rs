// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the desktop entry collection and derives optional visual stacks.

use super::{
    DesktopItem, DesktopItemId, DesktopItemKind, DesktopPosition, DesktopPreferences, DesktopStack,
    DesktopTrashState, StackGrouping, stacks::build_stacks,
};

/// Errors returned when changing the desktop entry collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopManagerError {
    DuplicateItem,
    MissingItem,
    SystemItem,
}

/// Mutable model for one user's desktop canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopManager {
    items: Vec<DesktopItem>,
    preferences: DesktopPreferences,
    trash_state: DesktopTrashState,
}

impl DesktopManager {
    pub fn items(&self) -> &[DesktopItem] {
        &self.items
    }
    pub const fn preferences(&self) -> &DesktopPreferences {
        &self.preferences
    }
    pub fn preferences_mut(&mut self) -> &mut DesktopPreferences {
        &mut self.preferences
    }
    pub const fn trash_state(&self) -> DesktopTrashState {
        self.trash_state
    }

    /// Updates the visual state supplied by the Trash service.
    pub fn set_trash_state(&mut self, state: DesktopTrashState) {
        self.trash_state = state;
    }

    pub fn add_item(&mut self, item: DesktopItem) -> Result<(), DesktopManagerError> {
        if self.items.iter().any(|existing| existing.id() == item.id()) {
            return Err(DesktopManagerError::DuplicateItem);
        }
        self.items.push(item);
        Ok(())
    }

    pub fn remove_item(&mut self, id: &DesktopItemId) -> Result<DesktopItem, DesktopManagerError> {
        let index = self
            .items
            .iter()
            .position(|item| item.id() == id)
            .ok_or(DesktopManagerError::MissingItem)?;
        if matches!(self.items[index].kind(), DesktopItemKind::Trash) {
            return Err(DesktopManagerError::SystemItem);
        }
        Ok(self.items.remove(index))
    }

    pub fn set_item_position(
        &mut self,
        id: &DesktopItemId,
        position: DesktopPosition,
    ) -> Result<(), DesktopManagerError> {
        let item = self
            .items
            .iter_mut()
            .find(|item| item.id() == id)
            .ok_or(DesktopManagerError::MissingItem)?;
        item.set_position(position);
        Ok(())
    }

    pub fn stacks(&self) -> Vec<DesktopStack> {
        let Some(grouping) = self.preferences.stack_grouping() else {
            return Vec::new();
        };
        build_stacks(&self.items, grouping, |id| {
            self.preferences.is_excluded_from_stacks(id)
        })
    }

    pub fn set_stack_grouping(&mut self, grouping: Option<StackGrouping>) {
        self.preferences.set_stack_grouping(grouping);
    }
}

impl Default for DesktopManager {
    fn default() -> Self {
        let trash = DesktopItem::new(
            DesktopItemId::new("system:trash").expect("static desktop item ID is valid"),
            "Cestino",
            DesktopItemKind::Trash,
            DesktopPosition::new(32, 32),
        );
        Self {
            items: vec![trash],
            preferences: DesktopPreferences::default(),
            trash_state: DesktopTrashState::default(),
        }
    }
}

