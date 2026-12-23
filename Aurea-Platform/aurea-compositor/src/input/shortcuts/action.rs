// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic actions produced by the desktop shortcut resolver.

/// Desktop action triggered by a registered global shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    /// Create a virtual workspace (`Win+Ctrl+D`).
    CreateWorkspace,
    /// Close the active virtual workspace (`Win+Ctrl+F4`).
    RemoveWorkspace,
    /// Move to the previous virtual workspace.
    PreviousWorkspace,
    /// Move to the next virtual workspace.
    NextWorkspace,
    /// Move the active window to the previous virtual workspace.
    MoveActiveWindowToPreviousWorkspace,
    /// Move the active window to the next virtual workspace.
    MoveActiveWindowToNextWorkspace,
    /// Open the Windows-inspired Snap Layout picker.
    ShowSnapLayouts,
    /// Open the desktop overview.
    ShowOverview,
    /// Dismiss the currently presented desktop panel.
    DismissPanel,
    /// Toggle the application Launcher with the standalone Super key.
    ToggleLauncher,
    /// Toggle the system emoji picker.
    ToggleEmojiPicker,
    /// Show the clipboard-history flyout (Windows 11 `Win+V`).
    ShowClipboardHistory,
    /// Toggle the notification center (Windows 11 `Win+N`).
    ToggleNotificationCenter,
    /// Open the native System Settings surface (`Win+I`).
    OpenSystemSettings,
    /// Toggle Quick Settings (`Win+A`).
    ToggleQuickSettings,
    /// Open the Sound settings page (`Win+Ctrl+V`).
    OpenSoundSettings,
    /// Open the Accessibility settings page (`Win+U`).
    OpenAccessibilitySettings,
    /// Open the Display settings page (`Win+P`).
    OpenDisplaySettings,
    /// Minimize every window on the active desktop (`Win+M`).
    MinimizeAllWindows,
    /// Restore windows minimized on the active desktop (`Win+Shift+M`).
    RestoreMinimizedWindows,
    /// Toggle Show Desktop (`Win+D`).
    ToggleShowDesktop,
    /// Minimize every window except the active one (`Win+Home`).
    MinimizeOtherWindows,
    /// Snap the active window to the left half of its output (`Win+Left`).
    SnapActiveWindowLeft,
    /// Snap the active window to the right half of its output (`Win+Right`).
    SnapActiveWindowRight,
    /// Maximize the active window (`Win+Up`).
    MaximizeActiveWindow,
    /// Restore a maximized window or minimize a normal window (`Win+Down`).
    MinimizeOrRestoreActiveWindow,
    /// Move the active window to the adjacent output on the left (`Win+Shift+Left`).
    MoveActiveWindowToPreviousOutput,
    /// Move the active window to the adjacent output on the right (`Win+Shift+Right`).
    MoveActiveWindowToNextOutput,
    /// Maximize the active window vertically (`Win+Shift+Up`).
    MaximizeActiveWindowVertically,
    /// Restore the geometry saved by vertical maximize (`Win+Shift+Down`).
    RestoreActiveWindowVerticalGeometry,
    /// Snap the active window to the upper half of its output (`Win+Alt+Up`).
    SnapActiveWindowTop,
    /// Snap the active window to the lower half of its output (`Win+Alt+Down`).
    SnapActiveWindowBottom,
    /// Open Fides, the system file manager (`Win+E`).
    OpenFides,
    /// Open the native Run dialog (`Win+R`).
    OpenRunDialog,
}
