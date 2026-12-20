// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Menu row placement in pixels, independent from drawing.

use crate::MenuGroup;
use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;

const LEFT_MARGIN: f32 = 12.0;
const ITEM_PADDING: f32 = 14.0;
const SEPARATOR_GAP: f32 = 12.0;
/// Radius of the round new tab button.
pub const NEW_TAB_RADIUS: f32 = 16.0;

/// Label shown for a menu group.
pub fn group_label(group: MenuGroup) -> &'static str {
    match group {
        MenuGroup::File => text(T::MenuFile),
        MenuGroup::Edit => text(T::MenuEdit),
        MenuGroup::View => text(T::MenuView),
        MenuGroup::Tabs => text(T::MenuTabs),
        MenuGroup::Help => text(T::MenuHelp),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    Group(MenuGroup),
    NewTab,
    Nothing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuLayout {
    /// (group, left x, right x) in pixels.
    pub items: Vec<(MenuGroup, f32, f32)>,
    pub separator_x: f32,
    pub new_tab_center_x: f32,
}

impl MenuLayout {
    /// Lay the groups out with labels measured by `measure`.
    pub fn compute(measure: impl Fn(&str) -> f32) -> Self {
        let mut x = LEFT_MARGIN;
        let items = MenuGroup::ORDERED
            .iter()
            .map(|&group| {
                let right = x + measure(group_label(group)) + 2.0 * ITEM_PADDING;
                let item = (group, x, right);
                x = right;
                item
            })
            .collect();
        let separator_x = x + SEPARATOR_GAP;
        Self {
            items,
            separator_x,
            new_tab_center_x: separator_x + SEPARATOR_GAP + NEW_TAB_RADIUS,
        }
    }

    pub fn hit(&self, x: f32) -> MenuHit {
        if (x - self.new_tab_center_x).abs() <= NEW_TAB_RADIUS {
            return MenuHit::NewTab;
        }
        self.items
            .iter()
            .find(|&&(_, left, right)| x >= left && x < right)
            .map_or(MenuHit::Nothing, |&(group, _, _)| MenuHit::Group(group))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_menu_layout_tests.rs"]
mod tests;
