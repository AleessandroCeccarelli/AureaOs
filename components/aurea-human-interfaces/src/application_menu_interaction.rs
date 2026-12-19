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
use crate::application_menu_layout::{ApplicationDropdownLayout, ApplicationMenuBarLayout};
use crate::geometry::Point;
use aurea_desktop_api::menus::MenuCommand;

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
    focused_menu: Option<usize>,
    focused_item: Option<usize>,
}

/// Renderer-independent visual state for one top-level menu category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ApplicationMenuCategoryVisualState {
    pub enabled: bool,
    pub hovered: bool,
    pub focused: bool,
    pub pressed: bool,
    pub expanded: bool,
}

impl ApplicationMenuCategoryVisualState {
    /// Disabled categories never receive interaction emphasis.
    pub const fn shows_emphasis(self) -> bool {
        self.enabled && (self.hovered || self.focused || self.pressed || self.expanded)
    }
}

impl ApplicationMenuBarState {
    pub const fn active_menu(self) -> Option<usize> {
        self.active_menu
    }

    pub const fn focused_menu(self) -> Option<usize> {
        self.focused_menu
    }

    pub const fn focused_item(self) -> Option<usize> {
        self.focused_item
    }

    /// Resolve category states for the renderer without coupling it to pointer devices.
    pub fn category_visual_state(
        self,
        menu_index: usize,
        menus: &[ApplicationMenuPresentation],
        hovered_menu: Option<usize>,
        pressed_menu: Option<usize>,
    ) -> ApplicationMenuCategoryVisualState {
        let enabled = menus.get(menu_index).is_some_and(|menu| {
            menu.groups
                .iter()
                .flat_map(|group| group.items.iter())
                .any(|item| item.enabled)
        });
        ApplicationMenuCategoryVisualState {
            enabled,
            hovered: hovered_menu == Some(menu_index),
            focused: self.focused_menu == Some(menu_index),
            pressed: pressed_menu == Some(menu_index),
            expanded: self.active_menu == Some(menu_index),
        }
    }

    /// Resolve one dropdown row's visual state from canonical menu identity and input state.
    pub fn item_visual_state(
        self,
        menu_index: usize,
        item_index: usize,
        menus: &[ApplicationMenuPresentation],
        hovered_item: Option<(usize, usize)>,
        pressed_item: Option<(usize, usize)>,
        checked: bool,
    ) -> crate::menus::MenuItemVisualState {
        let enabled = menus
            .get(menu_index)
            .and_then(|menu| item_at(menu, item_index))
            .is_some_and(|item| item.enabled);
        let is_active_menu = self.active_menu == Some(menu_index);
        crate::menus::MenuItemVisualState {
            enabled,
            hovered: enabled && hovered_item == Some((menu_index, item_index)),
            focused: enabled && is_active_menu && self.focused_item == Some(item_index),
            pressed: enabled && pressed_item == Some((menu_index, item_index)),
            checked: enabled && checked,
        }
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
        self.focused_menu = Some(menu_index);
        self.focused_item = first_enabled(menu);
        true
    }

    /// Closes the dropdown while retaining the top-level keyboard focus.
    pub fn close(&mut self) {
        self.active_menu = None;
        self.focused_item = None;
    }

    /// Clears all keyboard focus when the menu bar loses application focus.
    pub fn blur(&mut self) {
        self.close();
        self.focused_menu = None;
    }

    /// Moves keyboard focus across top-level categories, skipping empty menus.
    pub fn move_top_level_focus(
        &mut self,
        delta: isize,
        menus: &[ApplicationMenuPresentation],
    ) -> bool {
        if menus.is_empty() || delta == 0 {
            return false;
        }
        let count = menus.len() as isize;
        let start = self
            .focused_menu
            .map_or(if delta < 0 { 0 } else { count - 1 }, |focused| {
                focused as isize
            });
        for step in 1..=menus.len() {
            let index = (start + delta.signum() * step as isize).rem_euclid(count) as usize;
            if first_enabled(&menus[index]).is_some() {
                self.focused_menu = Some(index);
                return true;
            }
        }
        false
    }

    /// Moves focus to the next/previous enabled item, wrapping within a menu.
    pub fn move_item_focus(&mut self, delta: isize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(menu_index) = self.active_menu else {
            return false;
        };
        let Some(menu) = menus.get(menu_index) else {
            self.close();
            return false;
        };
        let enabled = enabled_indices(menu);
        if enabled.is_empty() {
            self.focused_item = None;
            return false;
        }
        let current = self
            .focused_item
            .and_then(|index| enabled.iter().position(|candidate| *candidate == index));
        let next = match current {
            Some(position) => {
                (position as isize + delta).rem_euclid(enabled.len() as isize) as usize
            }
            None if delta < 0 => enabled.len() - 1,
            None => 0,
        };
        self.focused_item = Some(enabled[next]);
        true
    }

    /// Switches to an adjacent top-level menu, wrapping and skipping empty menus.
    pub fn move_menu_focus(&mut self, delta: isize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(current) = self.active_menu else {
            return self.move_top_level_focus(delta, menus);
        };
        if menus.is_empty() {
            self.close();
            return false;
        }
        let count = menus.len() as isize;
        for step in 1..=menus.len() {
            let index =
                (current as isize + delta.signum() * step as isize).rem_euclid(count) as usize;
            if first_enabled(&menus[index]).is_some() {
                self.active_menu = Some(index);
                self.focused_menu = Some(index);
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
            ApplicationMenuKey::Escape => {
                if self.is_open() {
                    self.close();
                } else {
                    self.focused_menu = None;
                }
            }
            ApplicationMenuKey::ArrowDown => {
                if self.is_open() {
                    let _ = self.move_item_focus(1, menus);
                } else {
                    let index = self.focused_menu.unwrap_or(0);
                    let _ = self.open(index, menus);
                }
            }
            ApplicationMenuKey::ArrowUp => {
                if self.is_open() {
                    let _ = self.move_item_focus(-1, menus);
                } else {
                    let index = self.focused_menu.unwrap_or(0);
                    if self.open(index, menus)
                        && let Some(menu) = menus.get(index)
                    {
                        self.focused_item = enabled_indices(menu).last().copied();
                    }
                }
            }
            ApplicationMenuKey::ArrowLeft => {
                if self.is_open() {
                    let _ = self.move_menu_focus(-1, menus);
                } else {
                    let _ = self.move_top_level_focus(-1, menus);
                }
            }
            ApplicationMenuKey::ArrowRight => {
                if self.is_open() {
                    let _ = self.move_menu_focus(1, menus);
                } else {
                    let _ = self.move_top_level_focus(1, menus);
                }
            }
            ApplicationMenuKey::Enter | ApplicationMenuKey::Space => {
                if self.is_open() {
                    return self.activate_focused(menus);
                }
                let index = self.focused_menu.unwrap_or(0);
                let _ = self.open(index, menus);
            }
        }
        None
    }

    /// Pointer activation toggles a top-level menu. Clicking another menu
    /// while one is open switches directly to the new dropdown.
    pub fn press_menu(&mut self, menu_index: usize, menus: &[ApplicationMenuPresentation]) -> bool {
        if self.active_menu == Some(menu_index) {
            self.close();
            return true;
        }
        self.open(menu_index, menus)
    }

    /// Hovering a top-level item switches menus only while the menu bar is
    /// already engaged; ordinary pointer movement does not unexpectedly open it.
    pub fn hover_menu(&mut self, menu_index: usize, menus: &[ApplicationMenuPresentation]) -> bool {
        if !self.is_open() || self.active_menu == Some(menu_index) {
            return false;
        }
        self.open(menu_index, menus)
    }

    /// Hit-tests the dropdown and updates focus to an enabled command row.
    pub fn hover_dropdown(
        &mut self,
        point: Point,
        dropdown: &ApplicationDropdownLayout,
        menus: &[ApplicationMenuPresentation],
    ) -> bool {
        if !dropdown.bounds.contains(point) {
            return false;
        }
        let Some((index, _)) = dropdown
            .rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.layout.contains_pointer(point))
        else {
            return false;
        };
        self.focus_item(index, menus)
    }

    /// Activates the enabled row under the pointer and returns its semantic command.
    pub fn press_dropdown(
        &mut self,
        point: Point,
        dropdown: &ApplicationDropdownLayout,
        menus: &[ApplicationMenuPresentation],
    ) -> Option<MenuCommand> {
        if !dropdown.bounds.contains(point) {
            return None;
        }
        let (index, _) = dropdown
            .rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.layout.contains_pointer(point))?;
        if !self.focus_item(index, menus) {
            return None;
        }
        self.activate_focused(menus)
    }

    /// A press outside both the menu bar and active dropdown dismisses it.
    pub fn press_outside(
        &mut self,
        point: Point,
        bar: &ApplicationMenuBarLayout,
        dropdown: Option<&ApplicationDropdownLayout>,
    ) -> bool {
        if !self.is_open() {
            return false;
        }
        let inside_bar = bar.items.iter().any(|item| item.contains(point));
        let inside_dropdown = dropdown.is_some_and(|layout| layout.bounds.contains(point));
        if inside_bar || inside_dropdown {
            return false;
        }
        self.blur();
        true
    }

    /// Pointer selection changes the focused row without executing it.
    pub fn focus_item(&mut self, item_index: usize, menus: &[ApplicationMenuPresentation]) -> bool {
        let Some(menu_index) = self.active_menu else {
            return false;
        };
        let Some(menu) = menus.get(menu_index) else {
            return false;
        };
        if item_at(menu, item_index).is_some_and(|item| item.enabled) {
            self.focused_item = Some(item_index);
            true
        } else {
            false
        }
    }

    /// Activates the focused enabled command and closes the dropdown.
    pub fn activate_focused(
        &mut self,
        menus: &[ApplicationMenuPresentation],
    ) -> Option<MenuCommand> {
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
    menu.groups
        .iter()
        .flat_map(|group| group.items.iter())
        .position(|item| item.enabled)
}

fn enabled_indices(menu: &ApplicationMenuPresentation) -> Vec<usize> {
    menu.groups
        .iter()
        .flat_map(|group| group.items.iter())
        .enumerate()
        .filter_map(|(index, item)| item.enabled.then_some(index))
        .collect()
}

fn item_at(
    menu: &ApplicationMenuPresentation,
    index: usize,
) -> Option<&crate::application_menu::ApplicationMenuItemPresentation> {
    menu.groups
        .iter()
        .flat_map(|group| group.items.iter())
        .nth(index)
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_interaction_tests.rs"]
mod tests;
