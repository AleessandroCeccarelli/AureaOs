// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard and pointer interaction state for application menu bars.
//!
//! The controller is toolkit- and renderer-independent. It changes menu focus
//! and returns semantic commands; the owning application remains responsible
//! for executing and revalidating those commands.

use crate::application_menu::ApplicationMenuPresentation;
use aurea_desktop_api::menus::{MenuCategory, MenuCommand};

/// Keyboard navigation keys understood by the shared menu-bar controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationMenuKey {
    Escape,
    Enter,
    Space,
    ArrowDown,
    ArrowUp,
    ArrowLeft,
    ArrowRight,
}

/// Current menu-bar interaction state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ApplicationMenuBarState {
    active_menu: Option<usize>,
    focused_item: Option<usize>,
}

impl ApplicationMenuBarState {
    pub const fn active_menu(self) -> Option<usize> {
        self.active_menu
    }

    pub const fn focused_item(self) -> Option<usize> {
        self.focused_item
    }

    pub const fn is_open(self) -> bool {
        self.active_menu.is_some()
    }

    /// Opens a menu and focuses its first enabled command.
    pub fn open(&mut self, menu_index: usize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(menu) = menus.get(menu_index) else {
            return false;
        };
        self.active_menu = Some(menu_index);
        self.focused_item = first_enabled(menu);
        true
    }

    /// Closes the dropdown and clears its transient item focus.
    pub fn close(&mut self) {
        self.active_menu = None;
        self.focused_item = None;
    }

    /// Moves focus to the next/previous enabled item, wrapping within a menu.
    pub fn move_item_focus(&mut self, delta: isize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(menu_index) = self.active_menu else { return false };
        let Some(menu) = menus.get(menu_index) else { self.close(); return false };
        let enabled = enabled_indices(menu);
        if enabled.is_empty() {
            self.focused_item = None;
            return false;
        }
        let current = self.focused_item.and_then(|index| enabled.iter().position(|candidate| *candidate == index));
        let next = match current {
            Some(position) => (position as isize + delta).rem_euclid(enabled.len() as isize) as usize,
            None if delta < 0 => enabled.len() - 1,
            None => 0,
        };
        self.focused_item = Some(enabled[next]);
        true
    }

    /// Switches to an adjacent top-level menu, wrapping and skipping empty menus.
    pub fn move_menu_focus(&mut self, delta: isize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(current) = self.active_menu else { return false };
        if menus.is_empty() { self.close(); return false; }
        let count = menus.len() as isize;
        for step in 1..=menus.len() {
            let index = (current as isize + delta.signum() * step as isize).rem_euclid(count) as usize;
            if first_enabled(&menus[index]).is_some() {
                self.active_menu = Some(index);
                self.focused_item = first_enabled(&menus[index]);
                return true;
            }
        }
        self.focused_item = None;
        false
    }

    /// Handles menu navigation. Returns a command only for an enabled row.
    pub fn handle_key(
        &mut self,
        key: ApplicationMenuKey,
        menus: &[ApplicationMenuPresentation],
    ) -> Option<MenuCommand> {
        match key {
            ApplicationMenuKey::Escape => self.close(),
            ApplicationMenuKey::ArrowDown => { if !self.is_open() { let _ = self.open(0, menus); } else { let _ = self.move_item_focus(1, menus); } }
            ApplicationMenuKey::ArrowUp => { if !self.is_open() { let _ = self.open(0, menus); let _ = self.move_item_focus(-1, menus); } else { let _ = self.move_item_focus(-1, menus); } }
            ApplicationMenuKey::ArrowLeft => { let _ = self.move_menu_focus(-1, menus); }
            ApplicationMenuKey::ArrowRight => { let _ = self.move_menu_focus(1, menus); }
            ApplicationMenuKey::Enter | ApplicationMenuKey::Space => return self.activate_focused(menus),
        }
        None
    }

    /// Pointer selection changes the focused row without executing it.
    pub fn focus_item(&mut self, item_index: usize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(menu_index) = self.active_menu else { return false };
        let Some(menu) = menus.get(menu_index) else { return false };
        if item_at(menu, item_index).is_some_and(|item| item.enabled) {
            self.focused_item = Some(item_index);
            true
        } else {
            false
        }
    }

    /// Activates the focused enabled command and closes the dropdown.
    pub fn activate_focused(&mut self, menus: &[ApplicationMenuPresentation]) -> Option<MenuCommand> {
        let menu_index = self.active_menu?;
        let item_index = self.focused_item?;
        let command = item_at(menus.get(menu_index)?, item_index)
            .filter(|item| item.enabled)?
            .command;
        self.close();
        Some(command)
    }
}

fn first_enabled(menu: &ApplicationMenuPresentation) -> Option<usize> {
    menu.groups.iter().flat_map(|group| group.items.iter()).position(|item| item.enabled)
}

fn enabled_indices(menu: &ApplicationMenuPresentation) -> Vec<usize> {
    menu.groups.iter().flat_map(|group| group.items.iter()).enumerate()
        .filter_map(|(index, item)| item.enabled.then_some(index)).collect()
}

fn item_at(menu: &ApplicationMenuPresentation, index: usize) -> Option<&crate::application_menu::ApplicationMenuItemPresentation> {
    menu.groups.iter().flat_map(|group| group.items.iter()).nth(index)
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_interaction_tests.rs"]
mod tests;
