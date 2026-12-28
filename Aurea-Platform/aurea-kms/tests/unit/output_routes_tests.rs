// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn mode() -> DrmDisplayMode {
    DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
}

fn route(output: u128, connector: u32, crtc: u32) -> KmsOutputRoute {
    KmsOutputRoute::new(
        output,
        DrmConnectorId::new(connector),
        DrmCrtcId::new(crtc),
        mode(),
    )
}

fn clone_route(output: u128, connector: u32, crtc: u32, group: u64) -> KmsOutputRoute {
    KmsOutputRoute::new_in_clone_group(
        output,
        DrmConnectorId::new(connector),
        DrmCrtcId::new(crtc),
        mode(),
        group,
    )
}

#[test]
fn rejects_duplicate_output_connector_and_exclusive_crtc_ownership() {
    let mut routes = KmsOutputRouteRegistry::new();
    routes.insert(route(1, 10, 20)).unwrap();
    assert_eq!(
        routes.insert(route(1, 11, 21)),
        Err(KmsOutputRouteError::OutputAlreadyRouted)
    );
    assert_eq!(
        routes.insert(route(2, 10, 21)),
        Err(KmsOutputRouteError::ConnectorAlreadyAssigned)
    );
    assert_eq!(
        routes.insert(route(2, 11, 20)),
        Err(KmsOutputRouteError::CrtcAlreadyAssigned)
    );
    assert_eq!(routes.len(), 1);
}

#[test]
fn permits_only_explicit_same_mode_clone_group_to_share_crtc() {
    let mut routes = KmsOutputRouteRegistry::new();
    routes.insert(clone_route(1, 10, 20, 7)).unwrap();
    routes.insert(clone_route(2, 11, 20, 7)).unwrap();
    assert_eq!(routes.crtc_owner_count(DrmCrtcId::new(20)), 2);
    assert_eq!(routes.clone_group_member_count(7), 2);
    assert_eq!(
        routes.insert(route(3, 12, 20)),
        Err(KmsOutputRouteError::CrtcAlreadyAssigned)
    );
    assert_eq!(
        routes.insert(clone_route(3, 12, 20, 8)),
        Err(KmsOutputRouteError::CrtcAlreadyAssigned)
    );
}

#[test]
fn clone_group_cannot_split_across_crtcs_or_modes() {
    let mut routes = KmsOutputRouteRegistry::new();
    routes.insert(clone_route(1, 10, 20, 7)).unwrap();
    assert_eq!(
        routes.insert(clone_route(2, 11, 21, 7)),
        Err(KmsOutputRouteError::CloneGroupConflict)
    );
    let other_mode = DrmDisplayMode::new(2560, 1440, 60_000, 241_500, 2720, 1481, 0).unwrap();
    let mismatched = KmsOutputRoute::new_in_clone_group(
        2,
        DrmConnectorId::new(11),
        DrmCrtcId::new(20),
        other_mode,
        7,
    );
    assert_eq!(
        routes.insert(mismatched),
        Err(KmsOutputRouteError::CloneGroupConflict)
    );
}

#[test]
fn removing_one_clone_member_keeps_crtc_reserved_until_last_member() {
    let mut routes = KmsOutputRouteRegistry::new();
    routes.insert(clone_route(1, 10, 20, 7)).unwrap();
    routes.insert(clone_route(2, 11, 20, 7)).unwrap();
    routes.remove(1).unwrap();
    assert_eq!(routes.crtc_owner_count(DrmCrtcId::new(20)), 1);
    assert_eq!(
        routes.insert(route(3, 12, 20)),
        Err(KmsOutputRouteError::CrtcAlreadyAssigned)
    );
    routes.remove(2).unwrap();
    assert!(!routes.crtc_in_use(DrmCrtcId::new(20)));
    routes.insert(route(3, 12, 20)).unwrap();
}

#[test]
fn replaces_mode_route_after_commit_without_releasing_assignment() {
    let mut routes = KmsOutputRouteRegistry::new();
    let initial = route(1, 10, 20);
    routes.insert(initial).unwrap();
    let changed_mode = KmsOutputRoute::new(
        1,
        DrmConnectorId::new(10),
        DrmCrtcId::new(20),
        DrmDisplayMode::new(2560, 1440, 60_000, 241_500, 2720, 1481, 0).unwrap(),
    );
    assert_eq!(routes.replace_after_commit(changed_mode), Ok(initial));
    assert_eq!(routes.get(1).unwrap().mode(), changed_mode.mode());
}

#[test]
fn route_replacement_rejects_conflicts_without_mutating_current_route() {
    let mut routes = KmsOutputRouteRegistry::new();
    let initial = route(1, 10, 20);
    routes.insert(initial).unwrap();
    routes.insert(route(2, 11, 21)).unwrap();
    assert_eq!(
        routes.replace_after_commit(route(1, 11, 22)),
        Err(KmsOutputRouteError::ConnectorAlreadyAssigned)
    );
    assert_eq!(routes.get(1), Some(&initial));
}

#[test]
fn clone_member_cannot_leave_group_while_other_members_remain() {
    let mut routes = KmsOutputRouteRegistry::new();
    routes.insert(clone_route(1, 10, 20, 7)).unwrap();
    routes.insert(clone_route(2, 11, 20, 7)).unwrap();
    assert_eq!(
        routes.replace_after_commit(route(1, 10, 21)),
        Err(KmsOutputRouteError::CloneGroupConflict)
    );
    assert_eq!(routes.get(1).unwrap().clone_group(), Some(7));
}
