// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared visual presentation metadata for AureaOS menus.
//!
//! Menu command identity and ordering come from aurea-desktop-api. This module
//! supplies the single Fluent semantic glyph mapping used by menu bars,
//! context menus and window menus. It does not load or render SVG assets.

use crate::localization::{Locale, menu_command_label};
use crate::symbols::{SymbolName, SymbolVariant};
use aurea_desktop_api::menus::{MenuCategory, MenuCommand};

/// Icon and label metadata for one top-level menu category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuCategoryPresentation {
    pub category: MenuCategory,
    pub symbol: SymbolName,
}

impl MenuCategoryPresentation {
    pub const fn new(category: MenuCategory) -> Self {
        let symbol = match category {
            MenuCategory::File => SymbolName::Folder,
            MenuCategory::Edit => SymbolName::Edit,
            MenuCategory::View => SymbolName::View,
            MenuCategory::Navigate => SymbolName::Location,
            MenuCategory::Window => SymbolName::Window,
            MenuCategory::Help => SymbolName::HelpQuestion,
        };
        Self { category, symbol }
    }
}

/// Icon, localized label key and optional shortcut for a menu command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuCommandPresentation {
    pub command: MenuCommand,
    pub symbol: SymbolName,
    pub symbol_variant: SymbolVariant,
    pub label_key: &'static str,
    pub shortcut: Option<&'static str>,
}

impl MenuCommandPresentation {
    /// Return the canonical localized label for this shared command.
    pub const fn label(self, locale: Locale) -> &'static str {
        menu_command_label(self.command, locale)
    }

    /// Resolve the one canonical Fluent semantic glyph for a shared command.
    pub const fn new(command: MenuCommand) -> Self {
        let symbol = match command {
            MenuCommand::New => SymbolName::DocumentNew,
            MenuCommand::Open => SymbolName::FolderOpen,
            MenuCommand::Save | MenuCommand::SaveAs => SymbolName::DocumentSave,
            MenuCommand::Close => SymbolName::WindowClose,
            MenuCommand::Undo | MenuCommand::Redo => SymbolName::Edit,
            MenuCommand::Cut => SymbolName::EditCut,
            MenuCommand::Copy => SymbolName::EditCopy,
            MenuCommand::Paste => SymbolName::Clipboard,
            MenuCommand::SelectAll => SymbolName::Apps,
            MenuCommand::DeleteSelection => SymbolName::EditDelete,
            MenuCommand::Find => SymbolName::SystemSearch,
            MenuCommand::Refresh => SymbolName::SystemRestart,
            MenuCommand::ZoomIn => SymbolName::ZoomIn,
            MenuCommand::ZoomOut => SymbolName::ZoomOut,
            MenuCommand::ResetZoom => SymbolName::View,
            MenuCommand::Back | MenuCommand::Forward | MenuCommand::Up => SymbolName::Location,
            MenuCommand::NewWindow => SymbolName::Window,
            MenuCommand::Minimize => SymbolName::WindowMinimize,
            MenuCommand::MaximizeRestore => SymbolName::WindowMaximize,
            MenuCommand::ArrangeWindows => SymbolName::ViewGrid,
            MenuCommand::KeyboardShortcuts => SymbolName::InputKeyboard,
            MenuCommand::HelpContents => SymbolName::HelpQuestion,
            MenuCommand::About => SymbolName::Info,
            MenuCommand::Rename => SymbolName::Edit,
            MenuCommand::DeleteToTrash => SymbolName::EditDelete,
            MenuCommand::Properties => SymbolName::Info,
            MenuCommand::CreateFolder => SymbolName::FolderNew,
            MenuCommand::Share => SymbolName::Share,
            MenuCommand::OpenWith => SymbolName::Apps,
            MenuCommand::CopyPath => SymbolName::InsertLink,
            MenuCommand::PinToQuickAccess => SymbolName::Starred,
            MenuCommand::CreateShortcut => SymbolName::InsertLink,
            MenuCommand::Print => SymbolName::Printer,
            MenuCommand::OpenTerminalHere => SymbolName::Code,
            MenuCommand::ExtractHere | MenuCommand::ExtractTo | MenuCommand::CompressTo => {
                SymbolName::Archive
            }
            MenuCommand::FormatVolume => SymbolName::DriveHarddisk,
            MenuCommand::EjectVolume => SymbolName::DriveRemovableMedia,
            MenuCommand::SetAsWallpaper => SymbolName::Image,
            MenuCommand::OpenDisplaySettings | MenuCommand::OpenPersonalization => {
                SymbolName::PreferencesSystem
            }
        };
        Self {
            command,
            symbol,
            symbol_variant: SymbolVariant::Regular,
            label_key: command.localization_key(),
            shortcut: command.shortcut(),
        }
    }
}

/// Shared spacing and sizing tokens for menu rows in logical UI units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuMetrics {
    pub row_height: u32,
    pub horizontal_padding: u32,
    pub icon_size: u32,
    pub icon_column_width: u32,
    pub icon_label_gap: u32,
    pub shortcut_gap: u32,
    pub trailing_padding: u32,
}

impl Default for MenuMetrics {
    fn default() -> Self {
        Self {
            row_height: 36,
            horizontal_padding: 12,
            icon_size: 20,
            icon_column_width: 24,
            icon_label_gap: 10,
            shortcut_gap: 24,
            trailing_padding: 12,
        }
    }
}

/// Geometry for one menu row; icon and label share the same row hit target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItemLayout {
    pub row: crate::geometry::Rect,
    pub icon: crate::geometry::Rect,
    pub label: crate::geometry::Rect,
    pub shortcut: Option<crate::geometry::Rect>,
}

impl MenuItemLayout {
    /// Allocates aligned icon, label and optional shortcut columns.
    ///
    /// The caller supplies the measured label width and shortcut width so
    /// localization can expand naturally without hard-coded English sizing.
    pub fn new(
        row: crate::geometry::Rect,
        metrics: MenuMetrics,
        label_width: u32,
        shortcut_width: Option<u32>,
    ) -> Option<Self> {
        Self::new_with_shortcut_column(
            row,
            metrics,
            label_width,
            shortcut_width,
            shortcut_width.is_some(),
        )
    }

    /// Reserves one shared shortcut column for every row while creating a
    /// shortcut text rectangle only for rows that actually have a shortcut.
    pub fn new_with_shortcut_column(
        row: crate::geometry::Rect,
        metrics: MenuMetrics,
        label_width: u32,
        shortcut_column_width: Option<u32>,
        has_shortcut: bool,
    ) -> Option<Self> {
        use crate::geometry::Rect;

        if has_shortcut && shortcut_column_width.is_none() {
            return None;
        }
        if row.size.width == 0
            || row.size.height < metrics.row_height
            || metrics.icon_size == 0
            || metrics.icon_column_width < metrics.icon_size
        {
            return None;
        }

        let horizontal_padding = i32::try_from(metrics.horizontal_padding).ok()?;
        let icon_column_width = i32::try_from(metrics.icon_column_width).ok()?;
        let icon_label_gap = i32::try_from(metrics.icon_label_gap).ok()?;
        let icon_size = i32::try_from(metrics.icon_size).ok()?;
        let trailing_padding = i32::try_from(metrics.trailing_padding).ok()?;
        let shortcut_gap = i32::try_from(metrics.shortcut_gap).ok()?;
        let icon_x = row.origin.x.checked_add(horizontal_padding)?;
        let icon_y = row
            .origin
            .y
            .checked_add((i32::try_from(row.size.height).ok()? - icon_size) / 2)?;
        let icon = Rect::new(icon_x, icon_y, metrics.icon_size, metrics.icon_size);

        let label_x = icon_x
            .checked_add(icon_column_width)?
            .checked_add(icon_label_gap)?;
        let right_edge = row
            .origin
            .x
            .checked_add(i32::try_from(row.size.width).ok()?)?;
        let trailing = right_edge.checked_sub(trailing_padding)?;
        let shortcut_column_left = if let Some(width) = shortcut_column_width {
            let shortcut_x = trailing.checked_sub(i32::try_from(width).ok()?)?;
            let label_right = shortcut_x.checked_sub(shortcut_gap)?;
            if label_right < label_x || width == 0 {
                return None;
            }
            Some(shortcut_x)
        } else {
            None
        };
        let shortcut = if has_shortcut {
            let x = shortcut_column_left?;
            Some(Rect::new(
                x,
                row.origin.y,
                shortcut_column_width?,
                row.size.height,
            ))
        } else {
            None
        };
        let label_right = match shortcut_column_left {
            Some(x) => x.checked_sub(shortcut_gap)?,
            None => trailing,
        };
        let available_label_width = u32::try_from(label_right.checked_sub(label_x)?).ok()?;
        let label_width = label_width.min(available_label_width);
        if label_width == 0 {
            return None;
        }
        let label = Rect::new(label_x, row.origin.y, label_width, row.size.height);

        Some(Self {
            row,
            icon,
            label,
            shortcut,
        })
    }

    /// The entire row is the activation target, not only its label or glyph.
    pub fn contains_pointer(&self, point: crate::geometry::Point) -> bool {
        self.row.contains(point)
    }
}

/// Pointer and keyboard presentation state for a menu item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuItemVisualState {
    pub enabled: bool,
    pub hovered: bool,
    pub focused: bool,
    pub pressed: bool,
    pub checked: bool,
}

impl MenuItemVisualState {
    /// Disabled always wins over transient pointer and keyboard states.
    pub const fn is_interactive(self) -> bool {
        self.enabled
    }

    pub const fn shows_emphasis(self) -> bool {
        self.enabled && (self.hovered || self.focused || self.pressed || self.checked)
    }
}
