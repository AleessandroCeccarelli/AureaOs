// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic actions produced by the desktop shortcut resolver.

/// Desktop action triggered by a registered global shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    /// Move to the previous virtual workspace.
    PreviousWorkspace,
    /// Move to the next virtual workspace.
    NextWorkspace,
    /// Move the active window to the previous virtual workspace.
    MoveActiveWindowToPreviousWorkspace,
    /// Move the active window to the next virtual workspace.
    MoveActiveWindowToNextWorkspace,
    /// Increase the active workspace's master tile proportion.
    IncreaseTilingMasterRatio,
    /// Decrease the active workspace's master tile proportion.
    DecreaseTilingMasterRatio,
    /// Toggle the active workspace's manual split orientation.
    ToggleTilingSplitAxis,
    /// Restore an even 50/50 master split.
    ResetTilingMasterRatio,
    /// Open the Windows-inspired Snap Layout picker.
    ShowSnapLayouts,
    /// Restore the Snap group containing the focused window.
    RestoreFocusedSnapGroup,
    /// Dissolve the Snap group containing the focused window.
    DissolveFocusedSnapGroup,
    /// Open the desktop overview.
    ShowOverview,
    /// Open the overview of all application windows.
    ShowAppExpose,
    /// Dismiss the currently presented desktop panel.
    DismissPanel,
    /// Toggle the application Launcher with the standalone Super key.
    ToggleLauncher,
    /// Toggle the system emoji picker.
    ToggleEmojiPicker,
}
