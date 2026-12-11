// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated window-management provider
// Copyright (C) 2026 Alessandro Ceccarelli

//! Permission-enforcing adapter for application window-management requests.
//!
//! The adapter verifies the caller's current capability before delegating.
//! The window manager must independently enforce window ownership, workspace
//! policy, focus-stealing prevention and activation rules.

use std::sync::Arc;

use super::{
    ApplicationCapability, AuthenticatedApplication, PermissionBroker, PermissionBrokerError,
};
use crate::windows::{
    WindowCommand, WindowId, WindowManagementError, WindowManagementProvider, WorkspaceMoveRequest,
};

/// Window-management entry point for authenticated application requests.
pub struct AuthorizedWindowManagementProvider {
    broker: Arc<dyn PermissionBroker>,
    provider: Arc<dyn WindowManagementProvider>,
}

impl AuthorizedWindowManagementProvider {
    pub fn new(
        broker: Arc<dyn PermissionBroker>,
        provider: Arc<dyn WindowManagementProvider>,
    ) -> Self {
        Self { broker, provider }
    }

    pub fn request_window_command_for(
        &self,
        caller: &AuthenticatedApplication,
        window: &WindowId,
        command: WindowCommand,
    ) -> Result<(), WindowManagementError> {
        self.ensure_permission(caller)?;
        self.provider.request_window_command(window, command)
    }

    pub fn request_workspace_move_for(
        &self,
        caller: &AuthenticatedApplication,
        window: &WindowId,
        request: WorkspaceMoveRequest,
    ) -> Result<(), WindowManagementError> {
        self.ensure_permission(caller)?;
        self.provider.request_workspace_move(window, request)
    }

    fn ensure_permission(
        &self,
        caller: &AuthenticatedApplication,
    ) -> Result<(), WindowManagementError> {
        match self
            .broker
            .has_active_grant(caller, ApplicationCapability::WindowManagement)
        {
            Ok(true) => Ok(()),
            Ok(false) | Err(PermissionBrokerError::PermissionDenied) => {
                Err(WindowManagementError::AccessDenied)
            }
            Err(_) => Err(WindowManagementError::Unavailable),
        }
    }
}
