// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API tests
// Copyright (C) 2027 Alessandro Ceccarelli

use aurea_desktop_api::application::{
    ApplicationCapability, PermissionDecision, PermissionScope,
    capability_from_wire_id, capability_wire_id,
    permission_decision_from_wire_id, permission_decision_wire_id,
    permission_scope_from_wire_id, permission_scope_wire_id,
};

#[test]
fn every_capability_has_one_round_trippable_wire_identifier() {
    for capability in ApplicationCapability::ALL {
        let wire = capability_wire_id(*capability);
        assert_eq!(capability_from_wire_id(wire), Some(*capability));
    }
    assert_eq!(capability_from_wire_id("Notifications"), None);
    assert_eq!(capability_from_wire_id("unknown"), None);
}

#[test]
fn permission_scopes_round_trip_and_reject_unknown_values() {
    for scope in [PermissionScope::Session, PermissionScope::Persistent] {
        assert_eq!(permission_scope_from_wire_id(permission_scope_wire_id(scope)), Some(scope));
    }
    assert_eq!(permission_scope_from_wire_id("permanent"), None);
}

#[test]
fn permission_decisions_round_trip_and_reject_unknown_values() {
    for decision in [
        PermissionDecision::Granted,
        PermissionDecision::Denied,
        PermissionDecision::RequiresUserConsent,
    ] {
        assert_eq!(
            permission_decision_from_wire_id(permission_decision_wire_id(decision)),
            Some(decision),
        );
    }
    assert_eq!(permission_decision_from_wire_id("approved"), None);
}


#[test]
fn permission_grant_wire_ids_accept_only_canonical_decimal_u128_values() {
    use aurea_desktop_api::application::PermissionGrantId;

    assert_eq!(PermissionGrantId::from_wire_decimal("0").map(PermissionGrantId::as_u128), Some(0));
    assert_eq!(
        PermissionGrantId::from_wire_decimal("340282366920938463463374607431768211455")
            .map(PermissionGrantId::as_u128),
        Some(u128::MAX),
    );
    for invalid in ["", "00", "01", "-1", "+1", " 1", "1 ", "1.0", "1a",
        "340282366920938463463374607431768211456"] {
        assert_eq!(PermissionGrantId::from_wire_decimal(invalid), None, "{invalid}");
    }
}
