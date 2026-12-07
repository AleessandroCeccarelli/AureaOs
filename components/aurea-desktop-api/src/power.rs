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
    fn power_actions_have_stable_round_trip_identifiers() {
        for action in [PowerAction::Shutdown, PowerAction::Restart, PowerAction::Suspend] {
            assert_eq!(PowerAction::from_identifier(action.identifier()), Some(action));
        }
    }

    #[test]
    fn unknown_or_noncanonical_action_identifiers_are_rejected() {
        for identifier in ["", "poweroff", "Shutdown", "shutdown ", "hibernate", "suspend\n"] {
            assert_eq!(PowerAction::from_identifier(identifier), None);
        }
    }

    #[test]
    fn every_request_state_has_a_unique_stable_identifier() {
        let states = [
            PowerRequestState::AwaitingConfirmation,
            PowerRequestState::Processing,
            PowerRequestState::Accepted,
            PowerRequestState::Cancelled,
            PowerRequestState::Denied,
            PowerRequestState::Failed,
            PowerRequestState::Expired,
        ];
        let identifiers = states.map(PowerRequestState::identifier);
        for (index, identifier) in identifiers.iter().enumerate() {
            assert!(identifiers[..index].iter().all(|previous| previous != identifier));
            assert!(!identifier.is_empty());
        }
    }

    #[test]
    fn awaiting_confirmation_allows_only_explicit_terminal_or_processing_transitions() {
        use PowerRequestState::*;
        for next in [Processing, Cancelled, Denied, Failed, Expired] {
            assert!(AwaitingConfirmation.can_transition_to(next));
        }
        for next in [AwaitingConfirmation, Accepted] {
            assert!(!AwaitingConfirmation.can_transition_to(next));
        }
    }

    #[test]
    fn processing_can_finish_but_cannot_be_cancelled_or_expired() {
        use PowerRequestState::*;
        for next in [Accepted, Denied, Failed] {
            assert!(Processing.can_transition_to(next));
        }
        for next in [AwaitingConfirmation, Processing, Cancelled, Expired] {
            assert!(!Processing.can_transition_to(next));
        }
    }

    #[test]
    fn terminal_states_cannot_transition_again() {
        use PowerRequestState::*;
        for terminal in [Accepted, Cancelled, Denied, Failed, Expired] {
            for next in [
                AwaitingConfirmation,
                Processing,
                Accepted,
                Cancelled,
                Denied,
                Failed,
                Expired,
            ] {
                assert!(!terminal.can_transition_to(next));
            }
        }
    }
}
