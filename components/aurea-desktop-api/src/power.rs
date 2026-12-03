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
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            "shutdown" => Some(Self::Shutdown),
            "restart" => Some(Self::Restart),
            "suspend" => Some(Self::Suspend),
            _ => None,
        }
    }
}

/// Lifecycle state exposed for an accepted power request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerRequestState {
    /// The request is awaiting an explicit user decision.
    AwaitingConfirmation,
    /// The user approved the request and the backend is processing it.
    Processing,
    /// The backend accepted the requested transition.
    Accepted,
    /// The user or originating client cancelled the request before execution.
    Cancelled,
    /// The request was rejected by policy or authorization.
    Denied,
    /// The request could not be completed because the service or backend failed.
    Failed,
    /// The request expired before it could be completed.
    Expired,
}

impl PowerRequestState {
    /// Returns whether a transition to `next` is valid.
    ///
    /// Terminal states cannot transition again. A request can only enter
    /// processing after explicit confirmation while awaiting confirmation.
    pub const fn can_transition_to(self, next: Self) -> bool {
        use PowerRequestState::{
            Accepted, AwaitingConfirmation, Cancelled, Denied, Expired, Failed, Processing,
        };

        matches!(
            (self, next),
            (AwaitingConfirmation, Processing)
                | (AwaitingConfirmation, Cancelled)
                | (AwaitingConfirmation, Denied)
                | (AwaitingConfirmation, Failed)
                | (AwaitingConfirmation, Expired)
                | (Processing, Accepted)
                | (Processing, Denied)
                | (Processing, Failed)
        )
    }

    /// Returns the stable, language-neutral state identifier for IPC.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::AwaitingConfirmation => "awaiting-confirmation",
            Self::Processing => "processing",
            Self::Accepted => "accepted",
            Self::Cancelled => "cancelled",
            Self::Denied => "denied",
            Self::Failed => "failed",
            Self::Expired => "expired",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PowerAction, PowerRequestState};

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
    fn request_states_have_stable_ipc_identifiers() {
        assert_eq!(\n            PowerRequestState::AwaitingConfirmation.identifier(),\n            "awaiting-confirmation"\n        );
        assert_eq!(PowerRequestState::Processing.identifier(), "processing");
        assert_eq!(PowerRequestState::Accepted.identifier(), "accepted");
        assert_eq!(PowerRequestState::Cancelled.identifier(), "cancelled");
        assert_eq!(PowerRequestState::Denied.identifier(), "denied");
        assert_eq!(PowerRequestState::Failed.identifier(), "failed");
        assert_eq!(PowerRequestState::Expired.identifier(), "expired");
    }

    #[test]
    fn request_state_transitions_follow_the_lifecycle_contract() {
        use PowerRequestState::{
            Accepted, AwaitingConfirmation, Cancelled, Denied, Expired, Failed, Processing,
        };

        assert!(AwaitingConfirmation.can_transition_to(Processing));
        assert!(AwaitingConfirmation.can_transition_to(Cancelled));
        assert!(AwaitingConfirmation.can_transition_to(Denied));
        assert!(AwaitingConfirmation.can_transition_to(Failed));
        assert!(AwaitingConfirmation.can_transition_to(Expired));
        assert!(Processing.can_transition_to(Accepted));
        assert!(Processing.can_transition_to(Denied));
        assert!(Processing.can_transition_to(Failed));

        for terminal in [Accepted, Cancelled, Denied, Failed, Expired] {
            assert!(!terminal.can_transition_to(Processing));
            assert!(!terminal.can_transition_to(Accepted));
            assert!(!terminal.can_transition_to(terminal));
        }

        assert!(!AwaitingConfirmation.can_transition_to(Accepted));
        assert!(!Processing.can_transition_to(Cancelled));
        assert!(!Processing.can_transition_to(Expired));
    }

    #[test]
    fn unknown_power_action_identifiers_are_rejected() {
        assert_eq!(PowerAction::from_identifier("poweroff"), None);
        assert_eq!(PowerAction::from_identifier("sleep"), None);
        assert_eq!(PowerAction::from_identifier(""), None);
    }
}
