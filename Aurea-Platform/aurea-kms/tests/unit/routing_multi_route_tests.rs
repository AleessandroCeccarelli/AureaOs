// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::DrmEncoderRoutingObservation;
use aurea_drm::{DrmConnectorId, DrmDisplayMode};

fn mode(width: u32) -> DrmDisplayMode {
    DrmDisplayMode::new(width, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
}
fn candidate(
    connector: u32,
    encoder: u32,
    compatible: &[u32],
    current: Option<u32>,
    clone_group: Option<u64>,
    width: u32,
) -> KmsConnectorRouteCandidate {
    KmsConnectorRouteCandidate {
        connector: DrmConnectorId::new(connector),
        encoders: vec![DrmEncoderRoutingObservation {
            encoder_id: encoder,
            compatible_crtcs: compatible.iter().copied().map(DrmCrtcId::new).collect(),
            current_crtc: current.map(DrmCrtcId::new),
        }],
        current_crtc: current.map(DrmCrtcId::new),
        mode: mode(width),
        clone_group,
    }
}

#[test]
fn preserves_valid_current_assignments_and_is_order_independent() {
    let inputs = vec![
        candidate(9, 90, &[2, 3], Some(3), None, 1920),
        candidate(4, 40, &[2, 3], Some(2), None, 1920),
    ];
    let result =
        allocate_connector_routes(&[DrmCrtcId::new(2), DrmCrtcId::new(3)], &inputs).unwrap();
    assert_eq!(result[0].connector, DrmConnectorId::new(4));
    assert_eq!(result[0].crtc, Some(DrmCrtcId::new(2)));
    assert_eq!(result[1].connector, DrmConnectorId::new(9));
    assert_eq!(result[1].crtc, Some(DrmCrtcId::new(3)));
}

#[test]
fn allocates_distinct_crtcs_when_no_clone_policy_is_declared() {
    let inputs = vec![
        candidate(4, 40, &[2, 3], None, None, 1920),
        candidate(9, 90, &[2, 3], None, None, 1920),
    ];
    let result =
        allocate_connector_routes(&[DrmCrtcId::new(2), DrmCrtcId::new(3)], &inputs).unwrap();
    assert_eq!(result[0].crtc, Some(DrmCrtcId::new(2)));
    assert_eq!(result[1].crtc, Some(DrmCrtcId::new(3)));
}

#[test]
fn allows_shared_crtc_only_for_explicit_same_mode_clone_group() {
    let inputs = vec![
        candidate(4, 40, &[2], None, Some(7), 1920),
        candidate(9, 90, &[2], None, Some(7), 1920),
    ];
    let result = allocate_connector_routes(&[DrmCrtcId::new(2)], &inputs).unwrap();
    assert!(
        result
            .iter()
            .all(|item| item.crtc == Some(DrmCrtcId::new(2)))
    );
    let different_mode = vec![
        candidate(4, 40, &[2], None, Some(7), 1920),
        candidate(9, 90, &[2], None, Some(7), 2560),
    ];
    let result = allocate_connector_routes(&[DrmCrtcId::new(2)], &different_mode).unwrap();
    assert_eq!(result[0].crtc, Some(DrmCrtcId::new(2)));
    assert_eq!(result[1].crtc, None);
}

#[test]
fn clone_group_members_must_share_one_crtc_even_if_their_old_routes_differ() {
    let inputs = vec![
        candidate(4, 40, &[2, 3], Some(2), Some(5), 1920),
        candidate(9, 90, &[2, 3], Some(3), Some(5), 1920),
    ];
    let result =
        allocate_connector_routes(&[DrmCrtcId::new(2), DrmCrtcId::new(3)], &inputs).unwrap();
    assert_eq!(result[0].crtc, Some(DrmCrtcId::new(2)));
    assert_eq!(result[1].crtc, Some(DrmCrtcId::new(2)));
}

#[test]
fn rejects_reserved_zero_clone_group_id() {
    let inputs = vec![candidate(4, 40, &[2], None, Some(0), 1920)];
    assert_eq!(
        allocate_connector_routes(&[DrmCrtcId::new(2)], &inputs),
        Err(KmsRouteAllocationError::InvalidCloneGroup {
            connector: DrmConnectorId::new(4),
        })
    );
}

#[test]
fn rejects_duplicate_connector_and_crtc_inventory() {
    let duplicate = vec![
        candidate(4, 40, &[2], None, None, 1920),
        candidate(4, 41, &[2], None, None, 1920),
    ];
    assert_eq!(
        allocate_connector_routes(&[DrmCrtcId::new(2)], &duplicate),
        Err(KmsRouteAllocationError::DuplicateConnector(
            DrmConnectorId::new(4)
        ))
    );
    let one = vec![candidate(4, 40, &[2], None, None, 1920)];
    assert_eq!(
        allocate_connector_routes(&[DrmCrtcId::new(2), DrmCrtcId::new(2)], &one),
        Err(KmsRouteAllocationError::DuplicateAvailableCrtc(
            DrmCrtcId::new(2)
        ))
    );
}
