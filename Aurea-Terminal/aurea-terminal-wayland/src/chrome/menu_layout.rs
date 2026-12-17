// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Menu row placement in cell columns, independent from drawing.

use crate::MenuGroup;

const NEW_TAB_COLUMNS: usize = 3;

/// Label shown for a menu group.
pub fn group_label(group: MenuGroup) -> &'static str {
    match group {
        MenuGroup::File => "File",
        MenuGroup::Edit => "Edit",
        MenuGroup::View => "View",
        MenuGroup::Tabs => "Tabs",
        MenuGroup::Help => "Help",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    Group(MenuGroup),
    NewTab,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLayout {
    /// (group, first column, end column exclusive)
    pub items: Vec<(MenuGroup, usize, usize)>,
    pub new_tab_start: usize,
}

impl MenuLayout {
    pub fn compute() -> Self {
        let mut start = 1;
        let items = MenuGroup::ORDERED
            .iter()
            .map(|&group| {
                let end = start + group_label(group).chars().count() + 2;
                let item = (group, start, end);
                start = end + 1;
                item
            })
            .collect();
        Self {
            items,
            new_tab_start: start + 1,
        }
    }

    pub fn hit(&self, column: usize) -> MenuHit {
        if let Some(&(group, _, _)) = self
            .items
            .iter()
            .find(|&&(_, start, end)| column >= start && column < end)
        {
            return MenuHit::Group(group);
        }
        if column >= self.new_tab_start && column < self.new_tab_start + NEW_TAB_COLUMNS {
            MenuHit::NewTab
        } else {
            MenuHit::Nothing
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_menu_layout_tests.rs"]
mod tests;
