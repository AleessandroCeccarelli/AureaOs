// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated application menu-bar publication and command routing contracts.
//!
//! The transport adapter supplies identity from its authenticated peer. Menu
//! contents remain application-owned; this module validates and transports the
//! semantic model without taking ownership of application actions.

use crate::{
    application::ApplicationId,
    menus::{
        ApplicationMenuBar, MenuCategory, MenuCommand, MenuCommandInvocation, MenuCommandSource,
    },
};

/// Maximum number of command rows accepted in one published menu bar.
pub const MAX_APPLICATION_MENU_COMMANDS: usize = 96;

/// A complete application-owned menu bar bound to its authenticated owner.
///
/// The constructor is intended for trusted desktop transport adapters after
/// peer authentication. An IPC payload must never be allowed to choose the
/// ApplicationId passed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuBarRequest {
    application: ApplicationId,
    menu_bar: ApplicationMenuBar,
}

impl ApplicationMenuBarRequest {
    pub fn new(
        application: ApplicationId,
        menu_bar: ApplicationMenuBar,
    ) -> Result<Self, ApplicationMenuBarRequestError> {
        let menus = menu_bar.menus();
        if menus.is_empty() {
            return Err(ApplicationMenuBarRequestError::Empty);
        }
        if menus.len() > MenuCategory::ORDER.len() {
            return Err(ApplicationMenuBarRequestError::TooManyCategories);
        }

        let mut command_count = 0usize;
        for (index, menu) in menus.iter().enumerate() {
            if menus[..index]
                .iter()
                .any(|previous| previous.category() == menu.category())
            {
                return Err(ApplicationMenuBarRequestError::DuplicateCategory);
            }
            for item in menu.items() {
                command_count = command_count.saturating_add(1);
                if command_count > MAX_APPLICATION_MENU_COMMANDS {
                    return Err(ApplicationMenuBarRequestError::TooManyCommands);
                }
                if item.command.category() != menu.category() {
                    return Err(ApplicationMenuBarRequestError::CommandInWrongCategory);
                }
                if menus[..=index]
                    .iter()
                    .flat_map(|previous| previous.items())
                    .filter(|previous| previous.command == item.command)
                    .count()
                    > 1
                {
                    return Err(ApplicationMenuBarRequestError::DuplicateCommand);
                }
            }
        }

        Ok(Self {
            application,
            menu_bar,
        })
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn menu_bar(&self) -> &ApplicationMenuBar {
        &self.menu_bar
    }
}

/// Validation failures for application menu-bar publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationMenuBarRequestError {
    Empty,
    TooManyCategories,
    DuplicateCategory,
    TooManyCommands,
    DuplicateCommand,
    CommandInWrongCategory,
}

/// A command selected from an application-owned menu bar.
///
/// This is a delivery hint, not an authorization grant. The application must
/// revalidate its active document, focus, selection and permissions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuBarInvocation {
    application: ApplicationId,
    invocation: MenuCommandInvocation,
}

impl ApplicationMenuBarInvocation {
    pub fn new(application: ApplicationId, command: MenuCommand) -> Self {
        Self {
            application,
            invocation: MenuCommandInvocation {
                command,
                source: MenuCommandSource::MenuBar,
            },
        }
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub const fn invocation(&self) -> MenuCommandInvocation {
        self.invocation
    }
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_requests_tests.rs"]
mod tests;
