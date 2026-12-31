// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-display
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_drm::{DrmConnectorInterface, DrmConnectorResources, DrmDisplayMode};

fn mode() -> aurea_drm::DrmDisplayMode {
    DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
}

#[test]
fn joins_snapshot_identity_and_kms_assignment_without_guessing() {
    let device = DrmDeviceIdentity::from_device_number(0x44).unwrap();
    let connector = DrmConnectorId::new(7);
    let resources = DrmResourceSnapshot::new(
        vec![DrmConnectorResources::new(
            connector,
            DrmConnectorInterface::DisplayPort,
            1,
            DrmConnectorStatus::Connected,
            vec![2],
            vec![mode()],
            None,
        )],
        vec![DrmCrtcId::new(2)],
        Vec::new(),
    );
    let mut identity_evidence = HashMap::new();
    identity_evidence.insert(
        connector,
        DisplayIdentityEvidence::new(
            "/sys/devices/pci0000:00/0000:00:02.0/drm/card0-DP-1",
            *b"ACM",
            0x1234,
            Some("UNIT-7".to_owned()),
        )
        .unwrap(),
    );
    let mut crtc_assignments = HashMap::new();
    crtc_assignments.insert(connector, DrmCrtcId::new(2));

    let observation =
        DisplayTopologyObservation::from_device_scans(&[DisplayDeviceResourceObservation {
            device,
            resources,
            identity_evidence,
            crtc_assignments,
        }])
        .unwrap();

    assert_eq!(observation.observed_devices, vec![device]);
    assert_eq!(observation.connectors.len(), 1);
    assert_eq!(observation.connectors[0].connector, connector);
    assert_eq!(
        observation.connectors[0].assigned_crtc,
        Some(DrmCrtcId::new(2))
    );
    assert!(
        observation.connectors[0]
            .identity
            .as_ref()
            .unwrap()
            .has_unit_serial()
    );
}

#[test]
fn assignment_for_disconnected_connector_is_rejected() {
    let device = DrmDeviceIdentity::from_device_number(0x45).unwrap();
    let connector = DrmConnectorId::new(8);
    let resources = DrmResourceSnapshot::new(
        vec![DrmConnectorResources::new(
            connector,
            DrmConnectorInterface::DisplayPort,
            1,
            DrmConnectorStatus::Disconnected,
            Vec::new(),
            Vec::new(),
            None,
        )],
        vec![DrmCrtcId::new(3)],
        Vec::new(),
    );
    let mut crtc_assignments = HashMap::new();
    crtc_assignments.insert(connector, DrmCrtcId::new(3));
    let result =
        DisplayTopologyObservation::from_device_scans(&[DisplayDeviceResourceObservation {
            device,
            resources,
            identity_evidence: HashMap::new(),
            crtc_assignments,
        }]);
    assert_eq!(
        result,
        Err(DisplayTopologyError::AssignmentForDisconnectedConnector { device, connector }),
    );
}
