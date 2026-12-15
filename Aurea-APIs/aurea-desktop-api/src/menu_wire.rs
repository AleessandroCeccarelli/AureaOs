// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable D-Bus wire identifiers for shared menu commands and sections.
//!
//! These identifiers are protocol values, not localized labels. Keep this
//! mapping exhaustive and independent from Rust Debug output or enum layout.

use crate::menus::{ContextMenuSectionKind, MenuCommand};

/// Converts a semantic command to its stable lowercase snake_case wire ID.
pub const fn menu_command_wire_id(command: MenuCommand) -> &'static str {
    match command {
        MenuCommand::New => "new",
        MenuCommand::Open => "open",
        MenuCommand::Save => "save",
        MenuCommand::SaveAs => "save_as",
        MenuCommand::Close => "close",
        MenuCommand::Undo => "undo",
        MenuCommand::Redo => "redo",
        MenuCommand::Cut => "cut",
        MenuCommand::Copy => "copy",
        MenuCommand::Paste => "paste",
        MenuCommand::SelectAll => "select_all",
        MenuCommand::DeleteSelection => "delete_selection",
        MenuCommand::Find => "find",
        MenuCommand::Refresh => "refresh",
        MenuCommand::ZoomIn => "zoom_in",
        MenuCommand::ZoomOut => "zoom_out",
        MenuCommand::ResetZoom => "reset_zoom",
        MenuCommand::Back => "back",
        MenuCommand::Forward => "forward",
        MenuCommand::Up => "up",
        MenuCommand::NewWindow => "new_window",
        MenuCommand::Minimize => "minimize",
        MenuCommand::MaximizeRestore => "maximize_restore",
        MenuCommand::ArrangeWindows => "arrange_windows",
        MenuCommand::KeyboardShortcuts => "keyboard_shortcuts",
        MenuCommand::HelpContents => "help_contents",
        MenuCommand::About => "about",
        MenuCommand::Rename => "rename",
        MenuCommand::DeleteToTrash => "delete_to_trash",
        MenuCommand::Properties => "properties",
        MenuCommand::CreateFolder => "create_folder",
        MenuCommand::OpenTerminalHere => "open_terminal_here",
        MenuCommand::ExtractHere => "extract_here",
        MenuCommand::ExtractTo => "extract_to",
        MenuCommand::CompressTo => "compress_to",
        MenuCommand::FormatVolume => "format_volume",
        MenuCommand::EjectVolume => "eject_volume",
        MenuCommand::Share => "share",
        MenuCommand::OpenWith => "open_with",
        MenuCommand::CopyPath => "copy_path",
        MenuCommand::PinToQuickAccess => "pin_to_quick_access",
        MenuCommand::CreateShortcut => "create_shortcut",
        MenuCommand::Print => "print",
        MenuCommand::SetAsWallpaper => "set_as_wallpaper",
        MenuCommand::OpenDisplaySettings => "open_display_settings",
        MenuCommand::OpenPersonalization => "open_personalization",
    }
}

/// Resolves a stable command wire ID without accepting aliases or localized text.
pub fn menu_command_from_wire_id(value: &str) -> Option<MenuCommand> {
    Some(match value {
        "new" => MenuCommand::New,
        "open" => MenuCommand::Open,
        "save" => MenuCommand::Save,
        "save_as" => MenuCommand::SaveAs,
        "close" => MenuCommand::Close,
        "undo" => MenuCommand::Undo,
        "redo" => MenuCommand::Redo,
        "cut" => MenuCommand::Cut,
        "copy" => MenuCommand::Copy,
        "paste" => MenuCommand::Paste,
        "select_all" => MenuCommand::SelectAll,
        "delete_selection" => MenuCommand::DeleteSelection,
        "find" => MenuCommand::Find,
        "refresh" => MenuCommand::Refresh,
        "zoom_in" => MenuCommand::ZoomIn,
        "zoom_out" => MenuCommand::ZoomOut,
        "reset_zoom" => MenuCommand::ResetZoom,
        "back" => MenuCommand::Back,
        "forward" => MenuCommand::Forward,
        "up" => MenuCommand::Up,
        "new_window" => MenuCommand::NewWindow,
        "minimize" => MenuCommand::Minimize,
        "maximize_restore" => MenuCommand::MaximizeRestore,
        "arrange_windows" => MenuCommand::ArrangeWindows,
        "keyboard_shortcuts" => MenuCommand::KeyboardShortcuts,
        "help_contents" => MenuCommand::HelpContents,
        "about" => MenuCommand::About,
        "rename" => MenuCommand::Rename,
        "delete_to_trash" => MenuCommand::DeleteToTrash,
        "properties" => MenuCommand::Properties,
        "create_folder" => MenuCommand::CreateFolder,
        "open_terminal_here" => MenuCommand::OpenTerminalHere,
        "extract_here" => MenuCommand::ExtractHere,
        "extract_to" => MenuCommand::ExtractTo,
        "compress_to" => MenuCommand::CompressTo,
        "format_volume" => MenuCommand::FormatVolume,
        "eject_volume" => MenuCommand::EjectVolume,
        "share" => MenuCommand::Share,
        "open_with" => MenuCommand::OpenWith,
        "copy_path" => MenuCommand::CopyPath,
        "pin_to_quick_access" => MenuCommand::PinToQuickAccess,
        "create_shortcut" => MenuCommand::CreateShortcut,
        "print" => MenuCommand::Print,
        "set_as_wallpaper" => MenuCommand::SetAsWallpaper,
        "open_display_settings" => MenuCommand::OpenDisplaySettings,
        "open_personalization" => MenuCommand::OpenPersonalization,
        _ => return None,
    })
}

/// Converts a semantic section kind to its stable lowercase snake_case wire ID.
pub const fn context_menu_section_wire_id(kind: ContextMenuSectionKind) -> &'static str {
    match kind {
        ContextMenuSectionKind::Open => "open",
        ContextMenuSectionKind::FileActions => "file_actions",
        ContextMenuSectionKind::ArchiveActions => "archive_actions",
        ContextMenuSectionKind::VolumeActions => "volume_actions",
        ContextMenuSectionKind::SurfaceActions => "surface_actions",
        ContextMenuSectionKind::Properties => "properties",
        ContextMenuSectionKind::TextEditing => "text_editing",
    }
}

/// Resolves a stable section wire ID without accepting aliases.
pub fn context_menu_section_from_wire_id(value: &str) -> Option<ContextMenuSectionKind> {
    Some(match value {
        "open" => ContextMenuSectionKind::Open,
        "file_actions" => ContextMenuSectionKind::FileActions,
        "archive_actions" => ContextMenuSectionKind::ArchiveActions,
        "volume_actions" => ContextMenuSectionKind::VolumeActions,
        "surface_actions" => ContextMenuSectionKind::SurfaceActions,
        "properties" => ContextMenuSectionKind::Properties,
        "text_editing" => ContextMenuSectionKind::TextEditing,
        _ => return None,
    })
}
