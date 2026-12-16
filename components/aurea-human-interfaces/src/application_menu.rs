// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation model for application menu-bar dropdowns.
//!
//! This is deliberately separate from context-menu presentation: shortcut
//! labels belong to application menu-bar commands and are never added to
//! context-menu rows by this module.

use crate::localization::Locale;
use crate::menus::{MenuCategoryPresentation, MenuCommandPresentation, MenuItemLayout, MenuMetrics};
use crate::geometry::Rect;
use crate::symbols::{SymbolName, SymbolVariant};
use aurea_desktop_api::menus::{ApplicationMenu, MenuCommand, MenuCommandItem};

/// A fully resolved, renderer-independent application menu command row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationMenuItemPresentation {
    pub command: MenuCommand,
    pub symbol: SymbolName,
    pub symbol_variant: SymbolVariant,
    pub label: &'static str,
    /// Canonical Windows-style shortcut label, when the command has one.
    ///
    /// The value comes only from MenuCommand::shortcut(); callers must not
    /// maintain a second shortcut table.
    pub shortcut: Option<&'static str>,
    pub enabled: bool,
}

impl ApplicationMenuItemPresentation {
    pub const fn new(item: MenuCommandItem, locale: Locale) -> Self {
        let command = MenuCommandPresentation::new(item.command);
        Self {
            command: item.command,
            symbol: command.symbol,
            symbol_variant: command.symbol_variant,
            label: command.label(locale),
            shortcut: command.shortcut,
            enabled: item.is_enabled(),
        }
    }

    /// Build the shared row geometry using widths measured by the active text renderer.
    ///
    /// `shortcut_column_width` must be the maximum measured shortcut width for
    /// the dropdown, not just this row, so every shortcut shares one right edge.
    /// A width is rejected for commands without a canonical shortcut and is
    /// required for commands that have one.
    pub fn layout(
        self,
        row: Rect,
        metrics: MenuMetrics,
        measured_label_width: u32,
        shortcut_column_width: Option<u32>,
    ) -> Option<MenuItemLayout> {
        if self.shortcut.is_some() != shortcut_column_width.is_some() {
            return None;
        }
        MenuItemLayout::new(row, metrics, measured_label_width, shortcut_column_width)
    }

    /// Accessible description for assistive technology.
    ///
    /// The renderer can expose the label and shortcut as separate accessible
    /// properties; this combined form is useful where only one description is
    /// supported.
    pub fn accessible_label(self) -> String {
        match self.shortcut {
            Some(shortcut) => format!("{} ({shortcut})", self.label),
            None => self.label.to_owned(),
        }
    }
}

/// One visually separated command group in an application dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuGroupPresentation {
    pub items: Vec<ApplicationMenuItemPresentation>,
}

/// Resolved presentation for one top-level application menu dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuPresentation {
    pub category: MenuCategoryPresentation,
    pub groups: Vec<ApplicationMenuGroupPresentation>,
}

impl ApplicationMenuPresentation {
    /// Resolve labels, Fluent symbols, enabled state and canonical shortcuts
    /// without coupling the menu model to a graphics backend.
    pub fn new(menu: &ApplicationMenu, locale: Locale) -> Self {
        Self {
            category: MenuCategoryPresentation::new(menu.category()),
            groups: menu
                .groups()
                .iter()
                .map(|group| ApplicationMenuGroupPresentation {
                    items: group
                        .items()
                        .iter()
                        .copied()
                        .map(|item| ApplicationMenuItemPresentation::new(item, locale))
                        .collect(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_presentation_tests.rs"]
mod presentation_tests;
