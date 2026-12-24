// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn accepts_and_returns_finite_global_coordinates() {
    let mut state = PointerPositionState::default();
    assert!(state.set(-120.5, 48.25));
    assert_eq!(
        state.current().map(PointerPosition::coordinates),
        Some((-120.5, 48.25))
    );
}

#[test]
fn rejects_non_finite_coordinates_without_corrupting_position() {
    let mut state = PointerPositionState::default();
    assert!(state.set(12.0, 34.0));
    assert!(!state.set(f64::NAN, 1.0));
    assert!(!state.set(1.0, f64::INFINITY));
    assert_eq!(
        state.current().map(PointerPosition::coordinates),
        Some((12.0, 34.0))
    );
}

#[test]
fn clear_removes_the_authoritative_position() {
    let mut state = PointerPositionState::default();
    assert!(state.set(1.0, 2.0));
    state.clear();
    assert_eq!(state.current(), None);
}
