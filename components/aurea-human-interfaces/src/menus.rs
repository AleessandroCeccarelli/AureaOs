// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared visual presentation metadata for AureaOS menus.
//!
//! Menu command identity and ordering come from aurea-desktop-api. This module
//! supplies the single Fluent semantic glyph mapping used by menu bars,
//! context menus and window menus. It does not load or render SVG assets.

use aurea_desktop_api::menus::{MenuCategory, MenuCommand};
use crate::symbols::{SymbolName, SymbolVariant};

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
