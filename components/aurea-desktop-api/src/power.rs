// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Language-neutral power-management API contracts.
//!
//! These types describe application intent. They deliberately do not expose
//! systemd, systemctl, D-Bus transport details or backend implementation.

/// A supported request to change the system power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    /// Request system power-off.
    Shutdown,
    /// Request system reboot.
    Restart,
    /// Request system suspend.
    Suspend,
}

impl PowerAction {
    /// Returns the stable, language-neutral identifier used by public APIs.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::Shutdown => "shutdown",
            Self::Restart => "restart",
            Self::Suspend => "suspend",
        }
    }

    /// Parses a stable public action identifier.
    pub const fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            "shutdown" => Some(Self::Shutdown),
            "restart" => Some(Self::Restart),
            "suspend" => Some(Self::Suspend),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PowerAction;

    #[test]
    fn power_actions_have_stable_language_neutral_identifiers() {
        for (action, identifier) in [
            (PowerAction::Shutdown, "shutdown"),
            (PowerAction::Restart, "restart"),
            (PowerAction::Suspend, "suspend"),
        ] {
            assert_eq!(action.identifier(), identifier);
            assert_eq!(PowerAction::from_identifier(identifier), Some(action));
        }
    }

    #[test]
    fn unknown_power_action_identifiers_are_rejected() {
        assert_eq!(PowerAction::from_identifier("poweroff"), None);
        assert_eq!(PowerAction::from_identifier("sleep"), None);
        assert_eq!(PowerAction::from_identifier(""), None);
    }
}
