// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed compositor-to-Shell interaction messages.

use super::*;
use crate::menus::MenuCommand;
use crate::power::PowerAction;

/// A desktop-level intent resolved from a physical input gesture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
/// Typed compositor-to-Shell desktop interaction.
pub enum DesktopInteraction {
    WorkspaceChanged {
        workspace_id: u64,
        index: u8,
        count: u8,
    },
    ShowOverview,
    ShowAppExpose,
    ShowSnapLayouts,
    ShowContextMenu {
        position: DesktopPosition,
    },
    /// Opens the native System Settings surface.
    OpenSystemSettings,
    /// Opens the single System Settings surface at one service-owned section.
    OpenSettingsSection {
        section: SettingsSection,
    },
    /// Executes one explicit action from the native Bluetooth Settings page.
    BluetoothSettingsAction(BluetoothSettingsAction),
    /// Applies a user-selected interface locale; keyboard layout is unaffected.
    SetLocale {
        language_tag: String,
    },
    /// Dismisses whichever transient desktop panel is currently active.
    DismissActivePanel,
    /// Toggles the application launcher from the Dock's Aurea mark.
    ToggleLauncher,
    /// Requests the installed Fides file manager by its product identity.
    OpenFides,
    /// Opens the Shell-owned Run dialog; input is resolved by the Shell, never as a shell command.
    OpenRunDialog,
    /// Requests launching a user-pinned Quick Launch entry by its stable index.
    LaunchQuickLaunchEntry {
        index: usize,
    },
    /// Requests launching an installed application by its stable desktop-entry identity.
    LaunchInstalledApplication {
        desktop_entry_id: String,
    },
    /// Replaces one existing Dock favorite after dropping an installed app onto it.
    ReplaceDockFavorite {
        slot: usize,
        desktop_entry_id: String,
    },
    /// Toggles the shared Shell emoji, GIF and sticker picker.
    ToggleEmojiPicker,
    /// Toggles the Dock's shared Quick Settings panel.
    ToggleDockQuickSettings,
    /// Inserts text selected from a native Shell input panel into the focused text input.
    CommitInputText {
        selection: crate::emoji::EmojiSelection,
        target: crate::text_services::TextTargetGeneration,
    },
    /// Requests a system power action from a Launcher control.
    PowerActionRequested {
        action: PowerAction,
    },
    /// Confirms the currently displayed Shell power request.
    ConfirmPowerRequest,
    /// Cancels the currently displayed Shell power request.
    CancelPowerRequest,
    /// Approves the currently displayed application capability request by ID.
    ApproveApplicationPermission {
        request_id: u64,
    },
    /// Denies the currently displayed application capability request by ID.
    DenyApplicationPermission {
        request_id: u64,
    },
    /// Dismisses the desktop context menu without affecting other panels.
    DismissContextMenu,
    /// Activates a command selected from the desktop context menu.
    ContextMenuCommandSelected {
        command: MenuCommand,
    },
    DesktopItemSelected {
        id: String,
    },
    DesktopSelectionCleared,
    /// Activates a desktop item after a recognized double-click.
    DesktopItemActivated {
        id: String,
    },
}
