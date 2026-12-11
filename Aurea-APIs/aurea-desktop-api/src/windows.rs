// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application window-management contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe application-facing window-management requests.
//!
//! These contracts express intent only. The shell/compositor remains
//! authoritative for focus, placement, workspace policy and window lifecycle.

/// Opaque identifier assigned by the window manager.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WindowId(String);

impl WindowId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        (!value.trim().is_empty() && value.len() <= 128).then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Supported application requests for one of its own windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCommand {
    Minimize,
    ToggleMaximize,
    Restore,
    RequestClose,
    RequestActivation,
}

/// Request to change the workspace containing an application window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceMoveRequest {
    pub workspace_index: u8,
}

/// Public window-management service boundary.
///
/// The implementation must bind the request to the authenticated application
/// and reject attempts to manipulate windows owned by another application.
pub trait WindowManagementProvider: Send + Sync {
    fn request_window_command(
        &self,
        window: &WindowId,
        command: WindowCommand,
    ) -> Result<(), WindowManagementError>;

    fn request_workspace_move(
        &self,
        window: &WindowId,
        request: WorkspaceMoveRequest,
    ) -> Result<(), WindowManagementError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowManagementError {
    Unavailable,
    AccessDenied,
    WindowNotFound,
    InvalidWorkspace,
    OperationNotSupported,
}
