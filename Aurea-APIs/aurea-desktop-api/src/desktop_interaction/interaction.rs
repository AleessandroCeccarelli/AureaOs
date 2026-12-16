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
        index: u8,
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
    /// Applies an explicit preference from Privacy and Security → Clipboard.
    ClipboardHistorySettingsAction(ClipboardHistorySettingsAction),
    /// Applies a user-selected interface locale; keyboard layout is unaffected.
    SetLocale {
        language_tag: String,
    },
    /// Dismisses whichever transient desktop panel is currently active.
    DismissActivePanel,
    /// Toggles the application launcher from the Dock's Aurea mark.
    ToggleLauncher,
    /// Launches the first-party Aurea Terminal application from the Dock.
    LaunchTerminal,
    /// Toggles the shared Shell emoji, GIF and sticker picker.
    ToggleEmojiPicker,
    /// Opens the Dock-anchored clipboard history panel.
    OpenClipboardHistory,
    /// Opens the confirmation surface before deleting retained clipboard items.
    ConfirmClearClipboardHistory,
    /// Requests the Shell to clear retained clipboard history after confirmation.
    ClearClipboardHistory,
    /// Restores one retained Clipboard History representation as the active selection.
    RestoreClipboardHistory {
        entry_id: u64,
        mime_type: String,
    },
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
