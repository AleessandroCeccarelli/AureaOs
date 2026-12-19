// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared semantic menu contracts for first-party AureaOS applications.
//!
//! The model is toolkit-independent. It defines stable command identity,
//! canonical menu placement, contextual availability and invocation metadata.
//! Rendering, localization and command execution remain with the owning UI
//! and application service.

/// Canonical top-level application menu categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MenuCategory {
    File,
    Edit,
    View,
    Navigate,
    Window,
    Help,
}

impl MenuCategory {
    pub const ORDER: [Self; 6] = [
        Self::File,
        Self::Edit,
        Self::View,
        Self::Navigate,
        Self::Window,
        Self::Help,
    ];

    pub const fn localization_key(self) -> &'static str {
        match self {
            Self::File => "menu.file",
            Self::Edit => "menu.edit",
            Self::View => "menu.view",
            Self::Navigate => "menu.navigate",
            Self::Window => "menu.window",
            Self::Help => "menu.help",
        }
    }
}

/// Stable semantic identity for commands shared by AureaOS applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    New,
    Open,
    Save,
    SaveAs,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    DeleteSelection,
    Find,
    Refresh,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    Back,
    Forward,
    Up,
    NewWindow,
    Minimize,
    MaximizeRestore,
    ArrangeWindows,
    KeyboardShortcuts,
    HelpContents,
    About,
    Rename,
    DeleteToTrash,
    Properties,
    CreateFolder,
    OpenTerminalHere,
    ExtractHere,
    ExtractTo,
    CompressTo,
    FormatVolume,
    EjectVolume,
    Share,
    OpenWith,
    CopyPath,
    PinToQuickAccess,
    CreateShortcut,
    Print,
    SetAsWallpaper,
    OpenDisplaySettings,
    OpenPersonalization,
}

impl MenuCommand {
    pub const fn category(self) -> MenuCategory {
        match self {
            Self::New | Self::Open | Self::Save | Self::SaveAs | Self::Close => MenuCategory::File,
            Self::Undo
            | Self::Redo
            | Self::Cut
            | Self::Copy
            | Self::Paste
            | Self::SelectAll
            | Self::DeleteSelection
            | Self::Find => MenuCategory::Edit,
            Self::Refresh | Self::ZoomIn | Self::ZoomOut | Self::ResetZoom => MenuCategory::View,
            Self::Back | Self::Forward | Self::Up => MenuCategory::Navigate,
            Self::NewWindow | Self::Minimize | Self::MaximizeRestore | Self::ArrangeWindows => {
                MenuCategory::Window
            }
            Self::KeyboardShortcuts | Self::HelpContents | Self::About => MenuCategory::Help,
            Self::OpenTerminalHere => MenuCategory::Navigate,
            Self::Rename
            | Self::DeleteToTrash
            | Self::Properties
            | Self::CreateFolder
            | Self::SetAsWallpaper
            | Self::OpenDisplaySettings
            | Self::OpenPersonalization
            | Self::ExtractHere
            | Self::ExtractTo
            | Self::CompressTo
            | Self::FormatVolume
            | Self::EjectVolume
            | Self::Share
            | Self::OpenWith
            | Self::CopyPath
            | Self::PinToQuickAccess
            | Self::CreateShortcut
            | Self::Print => MenuCategory::File,
        }
    }

    pub const fn localization_key(self) -> &'static str {
        match self {
            Self::New => "command.new",
            Self::Open => "command.open",
            Self::Save => "command.save",
            Self::SaveAs => "command.save_as",
            Self::Close => "command.close",
            Self::Undo => "command.undo",
            Self::Redo => "command.redo",
            Self::Cut => "command.cut",
            Self::Copy => "command.copy",
            Self::Paste => "command.paste",
            Self::SelectAll => "command.select_all",
            Self::DeleteSelection => "command.delete_selection",
            Self::Find => "command.find",
            Self::Refresh => "command.refresh",
            Self::ZoomIn => "command.zoom_in",
            Self::ZoomOut => "command.zoom_out",
            Self::ResetZoom => "command.reset_zoom",
            Self::Back => "command.back",
            Self::Forward => "command.forward",
            Self::Up => "command.up",
            Self::NewWindow => "command.new_window",
            Self::Minimize => "command.minimize",
            Self::MaximizeRestore => "command.maximize_restore",
            Self::ArrangeWindows => "command.arrange_windows",
            Self::KeyboardShortcuts => "command.keyboard_shortcuts",
            Self::HelpContents => "command.help_contents",
            Self::About => "command.about",
            Self::Rename => "command.rename",
            Self::DeleteToTrash => "command.delete_to_trash",
            Self::Properties => "command.properties",
            Self::CreateFolder => "command.create_folder",
            Self::OpenTerminalHere => "command.open_terminal_here",
            Self::ExtractHere => "command.extract_here",
            Self::ExtractTo => "command.extract_to",
            Self::CompressTo => "command.compress_to",
            Self::FormatVolume => "command.format_volume",
            Self::EjectVolume => "command.eject_volume",
            Self::Share => "command.share",
            Self::OpenWith => "command.open_with",
            Self::CopyPath => "command.copy_path",
            Self::PinToQuickAccess => "command.pin_to_quick_access",
            Self::CreateShortcut => "command.create_shortcut",
            Self::Print => "command.print",
            Self::SetAsWallpaper => "command.set_as_wallpaper",
            Self::OpenDisplaySettings => "command.display_settings",
            Self::OpenPersonalization => "command.personalization",
        }
    }

    pub const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::New => Some("Ctrl+N"),
            Self::Open => Some("Ctrl+O"),
            Self::Save => Some("Ctrl+S"),
            Self::Print => Some("Ctrl+P"),
            Self::Undo => Some("Ctrl+Z"),
            Self::Redo => Some("Ctrl+Y"),
            Self::Cut => Some("Ctrl+X"),
            Self::Copy => Some("Ctrl+C"),
            Self::Paste => Some("Ctrl+V"),
            Self::SelectAll => Some("Ctrl+A"),
            Self::Find => Some("Ctrl+F"),
            Self::Close => Some("Ctrl+W"),
            _ => None,
        }
    }

    /// Resolves a normalized shortcut label through the canonical command map.
    ///
    /// Keyboard adapters should normalize platform input to this representation
    /// and dispatch the returned semantic command instead of maintaining their
    /// own shortcut-to-action table.
    pub fn from_shortcut(shortcut: &str) -> Option<Self> {
        const COMMANDS: [MenuCommand; 12] = [
            MenuCommand::New,
            MenuCommand::Open,
            MenuCommand::Print,
            MenuCommand::Undo,
            MenuCommand::Redo,
            MenuCommand::Cut,
            MenuCommand::Copy,
            MenuCommand::Paste,
            MenuCommand::SelectAll,
            MenuCommand::Find,
            MenuCommand::Save,
            MenuCommand::Close,
        ];

        COMMANDS
            .into_iter()
            .find(|command| command.shortcut() == Some(shortcut))
    }

    /// Resolves a physical key event using the same canonical shortcut table.
    ///
    /// The caller invokes this only for a key press directed at a focused
    /// application control. The compositor must not consume these app-level
    /// editing shortcuts as global desktop shortcuts.
    pub fn from_key_event(key: char, modifiers: MenuShortcutModifiers) -> Option<Self> {
        if !modifiers.control || modifiers.alt || modifiers.shift || modifiers.super_key {
            return None;
        }

        let key = key.to_ascii_uppercase();
        const COMMANDS: [MenuCommand; 12] = [
            MenuCommand::New,
            MenuCommand::Open,
            MenuCommand::Save,
            MenuCommand::Print,
            MenuCommand::Undo,
            MenuCommand::Redo,
            MenuCommand::Cut,
            MenuCommand::Copy,
            MenuCommand::Paste,
            MenuCommand::SelectAll,
            MenuCommand::Find,
            MenuCommand::Close,
        ];

        COMMANDS.into_iter().find(|command| {
            command.shortcut().is_some_and(|shortcut| {
                shortcut
                    .strip_prefix("Ctrl+")
                    .and_then(|shortcut_key| shortcut_key.chars().next())
                    == Some(key)
            })
        })
    }
}

/// Non-character keys that carry the classic Windows editing shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEditKey {
    Insert,
    Delete,
}

impl MenuCommand {
    /// Windows' alternate editing chords: Ctrl+Insert copies, Shift+Insert
    /// pastes and Shift+Delete cuts. They resolve to the same semantic
    /// commands as Ctrl+C, Ctrl+V and Ctrl+X.
    pub fn from_edit_key(key: MenuEditKey, modifiers: MenuShortcutModifiers) -> Option<Self> {
        if modifiers.alt || modifiers.super_key {
            return None;
        }
        match (key, modifiers.control, modifiers.shift) {
            (MenuEditKey::Insert, true, false) => Some(Self::Copy),
            (MenuEditKey::Insert, false, true) => Some(Self::Paste),
            (MenuEditKey::Delete, false, true) => Some(Self::Cut),
            _ => None,
        }
    }
}

/// Modifier state supplied by an application's focused-control keyboard adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuShortcutModifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

/// Capabilities of the current application focus/selection at menu-open time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuContext {
    pub has_selection: bool,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_select_all: bool,
    pub can_delete_selection: bool,
    pub can_new: bool,
    pub can_open_document: bool,
    pub can_save: bool,
    pub can_save_as: bool,
    pub can_print_document: bool,
    pub can_close_document: bool,
    pub can_find: bool,
    pub can_navigate_back: bool,
    pub can_navigate_forward: bool,
    pub can_navigate_up: bool,
    pub can_refresh: bool,
    pub can_zoom: bool,
    pub can_new_window: bool,
    pub can_minimize_window: bool,
    pub can_maximize_window: bool,
    pub can_arrange_windows: bool,
    pub can_show_help: bool,
    pub can_show_about: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_rename: bool,
    pub can_delete: bool,
    pub can_open: bool,
    pub can_show_properties: bool,
    pub can_open_terminal: bool,
    pub can_extract: bool,
    pub can_compress: bool,
    pub can_format_volume: bool,
    pub can_eject_volume: bool,
    pub can_share: bool,
    pub can_open_with: bool,
    pub can_copy_path: bool,
    pub can_pin_to_quick_access: bool,
    pub can_create_shortcut: bool,
    pub can_print: bool,
}

/// Availability is explicit; unsupported actions remain visible but disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommandState {
    Enabled,
    Disabled,
}

/// One command entry shared by menu bars and contextual menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuCommandItem {
    pub command: MenuCommand,
    pub state: MenuCommandState,
}

impl MenuCommandItem {
    pub const fn new(command: MenuCommand, enabled: bool) -> Self {
        Self {
            command,
            state: if enabled {
                MenuCommandState::Enabled
            } else {
                MenuCommandState::Disabled
            },
        }
    }

    pub const fn is_enabled(self) -> bool {
        matches!(self.state, MenuCommandState::Enabled)
    }
}

/// Semantic role of a secondary context-menu section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContextMenuSectionKind {
    Open,
    FileActions,
    ArchiveActions,
    VolumeActions,
    SurfaceActions,
    Properties,
    TextEditing,
}

/// A named, ordered group of secondary context-menu commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuSection {
    kind: ContextMenuSectionKind,
    items: Vec<MenuCommandItem>,
}

impl ContextMenuSection {
    pub fn new(
        kind: ContextMenuSectionKind,
        items: impl IntoIterator<Item = MenuCommandItem>,
    ) -> Self {
        Self {
            kind,
            items: items.into_iter().collect(),
        }
    }

    pub const fn kind(&self) -> ContextMenuSectionKind {
        self.kind
    }

    pub fn items(&self) -> &[MenuCommandItem] {
        &self.items
    }
}

/// A context-specific menu plan with a distinct primary command strip.
///
/// Primary actions are intentionally separate from secondary sections. A UI
/// can render them as a compact horizontal command row without guessing from
/// command names or relying on list positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuModel {
    primary_items: Vec<MenuCommandItem>,
    sections: Vec<ContextMenuSection>,
    items: Vec<MenuCommandItem>,
}

impl ContextMenuModel {
    pub fn new(
        primary_items: impl IntoIterator<Item = MenuCommandItem>,
        sections: impl IntoIterator<Item = ContextMenuSection>,
    ) -> Self {
        let primary_items: Vec<_> = primary_items.into_iter().collect();
        let sections: Vec<_> = sections
            .into_iter()
            .filter(|section| !section.items.is_empty())
            .collect();
        let mut items = primary_items.clone();
        for section in &sections {
            items.extend_from_slice(&section.items);
        }
        Self {
            primary_items,
            sections,
            items,
        }
    }

    /// Desktop background actions owned by the shell surface. These preserve
    /// the established four actions while giving them an explicit semantic
    /// section instead of the legacy ungrouped layout.
    pub fn for_desktop_background() -> Self {
        Self::new(
            [],
            [ContextMenuSection::new(
                ContextMenuSectionKind::SurfaceActions,
                [
                    MenuCommandItem::new(MenuCommand::CreateFolder, true),
                    MenuCommandItem::new(MenuCommand::SetAsWallpaper, true),
                    MenuCommandItem::new(MenuCommand::OpenDisplaySettings, true),
                    MenuCommandItem::new(MenuCommand::OpenPersonalization, true),
                ],
            )],
        )
    }

    pub fn for_text(context: MenuContext) -> Self {
        Self::new(
            [
                MenuCommandItem::new(MenuCommand::Cut, context.can_cut),
                MenuCommandItem::new(MenuCommand::Copy, context.can_copy),
                MenuCommandItem::new(MenuCommand::Paste, context.can_paste),
            ],
            [ContextMenuSection::new(
                ContextMenuSectionKind::TextEditing,
                [
                    MenuCommandItem::new(MenuCommand::Undo, context.can_undo),
                    MenuCommandItem::new(MenuCommand::Redo, context.can_redo),
                    MenuCommandItem::new(MenuCommand::SelectAll, context.can_select_all),
                ],
            )],
        )
    }

    /// Windows 11-inspired file selection: common commands in the primary
    /// strip, followed by grouped object-specific actions and Properties.
    pub fn for_file_item(context: MenuContext) -> Self {
        Self::new(
            [
                MenuCommandItem::new(MenuCommand::Cut, context.can_cut),
                MenuCommandItem::new(MenuCommand::Copy, context.can_copy),
                MenuCommandItem::new(MenuCommand::Rename, context.can_rename),
                MenuCommandItem::new(MenuCommand::Share, context.can_share),
                MenuCommandItem::new(MenuCommand::DeleteToTrash, context.can_delete),
            ],
            [
                ContextMenuSection::new(
                    ContextMenuSectionKind::Open,
                    [
                        MenuCommandItem::new(MenuCommand::Open, context.can_open),
                        MenuCommandItem::new(MenuCommand::OpenWith, context.can_open_with),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::FileActions,
                    [
                        MenuCommandItem::new(MenuCommand::CopyPath, context.can_copy_path),
                        MenuCommandItem::new(
                            MenuCommand::PinToQuickAccess,
                            context.can_pin_to_quick_access,
                        ),
                        MenuCommandItem::new(
                            MenuCommand::CreateShortcut,
                            context.can_create_shortcut,
                        ),
                        MenuCommandItem::new(MenuCommand::Print, context.can_print),
                        MenuCommandItem::new(
                            MenuCommand::OpenTerminalHere,
                            context.can_open_terminal,
                        ),
                        MenuCommandItem::new(MenuCommand::CompressTo, context.can_compress),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::Properties,
                    [MenuCommandItem::new(
                        MenuCommand::Properties,
                        context.can_show_properties,
                    )],
                ),
            ],
        )
    }

    /// Archive-only operations remain grouped and are supplied only when the
    /// archive service recognizes the selected format.
    pub fn for_archive_item(context: MenuContext) -> Self {
        Self::new(
            [
                MenuCommandItem::new(MenuCommand::Cut, context.can_cut),
                MenuCommandItem::new(MenuCommand::Copy, context.can_copy),
                MenuCommandItem::new(MenuCommand::Rename, context.can_rename),
                MenuCommandItem::new(MenuCommand::Share, context.can_share),
                MenuCommandItem::new(MenuCommand::DeleteToTrash, context.can_delete),
            ],
            [
                ContextMenuSection::new(
                    ContextMenuSectionKind::Open,
                    [
                        MenuCommandItem::new(MenuCommand::Open, context.can_open),
                        MenuCommandItem::new(MenuCommand::OpenWith, context.can_open_with),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::ArchiveActions,
                    [
                        MenuCommandItem::new(MenuCommand::ExtractHere, context.can_extract),
                        MenuCommandItem::new(MenuCommand::ExtractTo, context.can_extract),
                        MenuCommandItem::new(MenuCommand::CopyPath, context.can_copy_path),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::Properties,
                    [MenuCommandItem::new(
                        MenuCommand::Properties,
                        context.can_show_properties,
                    )],
                ),
            ],
        )
    }

    /// Volume actions are separated from ordinary file operations. Formatting
    /// remains a privileged destructive operation with confirmation.
    pub fn for_volume(context: MenuContext) -> Self {
        Self::new(
            [MenuCommandItem::new(MenuCommand::Open, context.can_open)],
            [
                ContextMenuSection::new(
                    ContextMenuSectionKind::VolumeActions,
                    [
                        MenuCommandItem::new(MenuCommand::Share, context.can_share),
                        MenuCommandItem::new(MenuCommand::EjectVolume, context.can_eject_volume),
                        MenuCommandItem::new(MenuCommand::FormatVolume, context.can_format_volume),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::Properties,
                    [MenuCommandItem::new(
                        MenuCommand::Properties,
                        context.can_show_properties,
                    )],
                ),
            ],
        )
    }

    pub fn for_folder_background(context: MenuContext) -> Self {
        Self::new(
            [MenuCommandItem::new(MenuCommand::Paste, context.can_paste)],
            [
                ContextMenuSection::new(
                    ContextMenuSectionKind::SurfaceActions,
                    [
                        MenuCommandItem::new(MenuCommand::CreateFolder, true),
                        MenuCommandItem::new(
                            MenuCommand::OpenTerminalHere,
                            context.can_open_terminal,
                        ),
                        MenuCommandItem::new(MenuCommand::Refresh, true),
                    ],
                ),
                ContextMenuSection::new(
                    ContextMenuSectionKind::Properties,
                    [MenuCommandItem::new(
                        MenuCommand::Properties,
                        context.can_show_properties,
                    )],
                ),
            ],
        )
    }

    pub fn primary_items(&self) -> &[MenuCommandItem] {
        &self.primary_items
    }

    pub fn sections(&self) -> &[ContextMenuSection] {
        &self.sections
    }

    /// Flattened compatibility view, preserving primary and section order.
    pub fn items(&self) -> &[MenuCommandItem] {
        &self.items
    }
}

/// Maximum number of commands accepted in one application context-menu request.
pub const MAX_CONTEXT_MENU_COMMANDS: usize = 15;

/// Application-owned context-menu content and its requested global anchor.
///
/// The application identity is supplied by the trusted desktop service after
/// transport authentication; applications must never be allowed to assert
/// another application's identity in an IPC payload. The model contains only
/// semantic commands and capability state, never file paths, text selections,
/// file descriptors or other private target data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationContextMenuRequest {
    application: crate::application::ApplicationId,
    anchor: crate::desktop_interaction::DesktopPosition,
    model: ContextMenuModel,
}

impl ApplicationContextMenuRequest {
    /// Creates a bounded request for an already authenticated application.
    pub fn new(
        application: crate::application::ApplicationId,
        anchor: crate::desktop_interaction::DesktopPosition,
        model: ContextMenuModel,
    ) -> Result<Self, ApplicationContextMenuRequestError> {
        let items = model.items();
        if items.is_empty() {
            return Err(ApplicationContextMenuRequestError::Empty);
        }
        if items.len() > MAX_CONTEXT_MENU_COMMANDS {
            return Err(ApplicationContextMenuRequestError::TooManyCommands);
        }
        for (index, item) in items.iter().enumerate() {
            if items[..index]
                .iter()
                .any(|previous| previous.command == item.command)
            {
                return Err(ApplicationContextMenuRequestError::DuplicateCommand);
            }
        }
        Ok(Self {
            application,
            anchor,
            model,
        })
    }

    pub fn application(&self) -> &crate::application::ApplicationId {
        &self.application
    }

    pub const fn anchor(&self) -> crate::desktop_interaction::DesktopPosition {
        self.anchor
    }

    pub fn model(&self) -> &ContextMenuModel {
        &self.model
    }
}

/// Validation failures for application context-menu requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationContextMenuRequestError {
    Empty,
    TooManyCommands,
    DuplicateCommand,
}

/// Identifies an action selected from an application-owned context menu.
///
/// This is a routing hint, not an authorization grant. The application and
/// owning service must revalidate the current target and permissions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationContextMenuInvocation {
    application: crate::application::ApplicationId,
    invocation: MenuCommandInvocation,
}

impl ApplicationContextMenuInvocation {
    pub fn new(application: crate::application::ApplicationId, command: MenuCommand) -> Self {
        Self {
            application,
            invocation: MenuCommandInvocation {
                command,
                source: MenuCommandSource::ContextMenu,
            },
        }
    }

    pub fn application(&self) -> &crate::application::ApplicationId {
        &self.application
    }

    pub const fn invocation(&self) -> MenuCommandInvocation {
        self.invocation
    }
}

/// Identifies the origin of a menu command so the application can validate it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuCommandSource {
    MenuBar,
    ContextMenu,
    KeyboardShortcut,
    CommandPalette,
}

/// A semantic command request. It contains no UI toolkit or backend handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuCommandInvocation {
    pub command: MenuCommand,
    pub source: MenuCommandSource,
}

#[cfg(test)]
#[path = "../tests/unit/menus_clipboard_context_tests.rs"]
mod clipboard_context_tests;

/// One visually separated group in a standard application menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuGroup {
    items: Vec<MenuCommandItem>,
}

impl MenuGroup {
    pub fn new(items: impl IntoIterator<Item = MenuCommandItem>) -> Self {
        Self {
            items: items.into_iter().collect(),
        }
    }

    pub fn items(&self) -> &[MenuCommandItem] {
        &self.items
    }
}

/// A standard top-level application menu and its ordered command groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenu {
    category: MenuCategory,
    groups: Vec<MenuGroup>,
}

impl ApplicationMenu {
    pub fn new(category: MenuCategory, groups: impl IntoIterator<Item = MenuGroup>) -> Self {
        Self {
            category,
            groups: groups
                .into_iter()
                .filter(|group| !group.items.is_empty())
                .collect(),
        }
    }

    pub const fn category(&self) -> MenuCategory {
        self.category
    }

    pub fn groups(&self) -> &[MenuGroup] {
        &self.groups
    }

    pub fn items(&self) -> impl Iterator<Item = &MenuCommandItem> {
        self.groups.iter().flat_map(|group| group.items.iter())
    }
}

/// Canonical menu bar shared by first-party AureaOS applications.
///
/// Every application receives the same top-level menus and command ordering.
/// The owning application supplies current capabilities; unsupported commands
/// remain present but disabled. Application-specific commands may be appended
/// after the shared groups without changing their order or identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuBar {
    menus: Vec<ApplicationMenu>,
}

impl ApplicationMenuBar {
    pub fn standard(context: MenuContext) -> Self {
        use MenuCategory as Category;
        use MenuCommand as Command;
        let item = MenuCommandItem::new;
        Self {
            menus: vec![
                ApplicationMenu::new(
                    Category::File,
                    [
                        MenuGroup::new([
                            item(Command::New, context.can_new),
                            item(Command::Open, context.can_open_document),
                        ]),
                        MenuGroup::new([
                            item(Command::Save, context.can_save),
                            item(Command::SaveAs, context.can_save_as),
                        ]),
                        MenuGroup::new([
                            item(Command::Print, context.can_print_document),
                            item(Command::Close, context.can_close_document),
                        ]),
                    ],
                ),
                ApplicationMenu::new(
                    Category::Edit,
                    [
                        MenuGroup::new([
                            item(Command::Undo, context.can_undo),
                            item(Command::Redo, context.can_redo),
                        ]),
                        MenuGroup::new([
                            item(Command::Cut, context.can_cut),
                            item(Command::Copy, context.can_copy),
                            item(Command::Paste, context.can_paste),
                            item(Command::DeleteSelection, context.can_delete_selection),
                        ]),
                        MenuGroup::new([
                            item(Command::SelectAll, context.can_select_all),
                            item(Command::Find, context.can_find),
                        ]),
                    ],
                ),
                ApplicationMenu::new(
                    Category::View,
                    [
                        MenuGroup::new([item(Command::Refresh, context.can_refresh)]),
                        MenuGroup::new([
                            item(Command::ZoomIn, context.can_zoom),
                            item(Command::ZoomOut, context.can_zoom),
                            item(Command::ResetZoom, context.can_zoom),
                        ]),
                    ],
                ),
                ApplicationMenu::new(
                    Category::Navigate,
                    [MenuGroup::new([
                        item(Command::Back, context.can_navigate_back),
                        item(Command::Forward, context.can_navigate_forward),
                        item(Command::Up, context.can_navigate_up),
                    ])],
                ),
                ApplicationMenu::new(
                    Category::Window,
                    [
                        MenuGroup::new([item(Command::NewWindow, context.can_new_window)]),
                        MenuGroup::new([
                            item(Command::Minimize, context.can_minimize_window),
                            item(Command::MaximizeRestore, context.can_maximize_window),
                            item(Command::ArrangeWindows, context.can_arrange_windows),
                        ]),
                    ],
                ),
                ApplicationMenu::new(
                    Category::Help,
                    [
                        MenuGroup::new([
                            item(Command::KeyboardShortcuts, context.can_show_help),
                            item(Command::HelpContents, context.can_show_help),
                        ]),
                        MenuGroup::new([item(Command::About, context.can_show_about)]),
                    ],
                ),
            ],
        }
    }

    pub fn menus(&self) -> &[ApplicationMenu] {
        &self.menus
    }

    pub fn menu(&self, category: MenuCategory) -> Option<&ApplicationMenu> {
        self.menus.iter().find(|menu| menu.category == category)
    }
}
