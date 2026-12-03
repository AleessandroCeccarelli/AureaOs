// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Default configuration and unit tests for the AureaOS desktop shell.

use aurea_human_interfaces::localization::Locale;

/// Basic configuration for the Aurea Shell.
pub struct ShellConfig {
    /// Name displayed by the shell.
    pub name: &'static str,
    /// Language selected for first-party desktop interfaces.
    pub locale: Locale,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            name: "Aurea Shell",
            locale: Locale::from_environment(),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/config.rs"]
mod tests;
