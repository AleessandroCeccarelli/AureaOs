// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-session
// Copyright (C) 2026 Alessandro Ceccarelli

use super::SessionDeviceId;

#[test]
fn stable_identity_preserves_registration_number() {
    let identity = SessionDeviceId::new(42);
    assert_eq!(identity.get(), 42);
}

#[test]
fn identities_are_distinct_and_hashable() {
    use std::collections::HashSet;
    let first = SessionDeviceId::new(1);
    let second = SessionDeviceId::new(2);
    let identities = HashSet::from([first, second]);
    assert_eq!(identities.len(), 2);
    assert!(identities.contains(&first));
    assert!(identities.contains(&second));
}
