// SPDX-License-Identifier: GPL-3.0-or-later
// Power API tests migrated from src/tests/power.rs.
use super::{PowerAction, PowerRequestState};

#[test]
fn power_actions_have_stable_round_trip_identifiers() {
    for action in [
        PowerAction::Shutdown,
        PowerAction::Restart,
        PowerAction::Suspend,
    ] {
        assert_eq!(
            PowerAction::from_identifier(action.identifier()),
            Some(action)
        );
    }
}

#[test]
fn unknown_or_noncanonical_action_identifiers_are_rejected() {
    for identifier in [
        "",
        "poweroff",
        "Shutdown",
        "shutdown ",
        "hibernate",
        "suspend\n",
    ] {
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
        assert!(
            identifiers[..index]
                .iter()
                .all(|previous| previous != identifier)
        );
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
