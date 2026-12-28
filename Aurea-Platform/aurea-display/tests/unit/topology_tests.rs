// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-display
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::{DisplayDeviceRuntime, DisplayOutputRegistry};

fn identity(path: &str, serial: &str) -> DisplayIdentityEvidence {
    DisplayIdentityEvidence::new(path, *b"ACM", 0x1234, Some(serial.to_owned()))
        .expect("valid identity")
}

fn device(raw: u64) -> DisplayDeviceRuntime {
    let identity = DrmDeviceIdentity::from_device_number(raw).unwrap();
    let mut runtime = DisplayDeviceRuntime::new(identity);
    runtime.activate_after_session_open().unwrap();
    runtime
}

#[test]
fn complete_scan_can_represent_a_device_with_no_connectors() {
    let registry = DisplayOutputRegistry::new();
    let device_id = DrmDeviceIdentity::from_device_number(0x10).unwrap();
    let observation = DisplayTopologyObservation {
        observed_devices: vec![device_id],
        connectors: Vec::new(),
    };
    let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
    assert!(plan.new_outputs.is_empty());
    assert!(plan.missing_outputs.is_empty());
}

#[test]
fn duplicate_connector_observations_reject_the_entire_plan() {
    let registry = DisplayOutputRegistry::new();
    let device_id = DrmDeviceIdentity::from_device_number(0x11).unwrap();
    let connector = DrmConnectorId::new(4);
    let item = DisplayConnectorObservation {
        device: device_id,
        connector,
        status: DrmConnectorStatus::Connected,
        identity: Some(identity("/sys/gpu0#DP-1", "UNIT-4")),
        assigned_crtc: Some(DrmCrtcId::new(2)),
    };
    let observation = DisplayTopologyObservation {
        observed_devices: vec![device_id],
        connectors: vec![item.clone(), item],
    };
    assert_eq!(
        DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]),
        Err(DisplayTopologyError::DuplicateDeviceConnector {
            device: device_id,
            connector
        }),
    );
}

#[test]
fn known_physical_output_is_not_marked_missing_without_crtc_assignment() {
    let mut registry = DisplayOutputRegistry::new();
    let device_id = DrmDeviceIdentity::from_device_number(0x12).unwrap();
    let mut runtime = device(0x12);
    let evidence = identity("/sys/gpu0#DP-1", "UNIT-5");
    let output = runtime
        .register_output(
            &mut registry,
            DrmConnectorId::new(5),
            DrmCrtcId::new(3),
            evidence.clone(),
        )
        .unwrap();
    let observation = DisplayTopologyObservation {
        observed_devices: vec![device_id],
        connectors: vec![DisplayConnectorObservation {
            device: device_id,
            connector: DrmConnectorId::new(5),
            status: DrmConnectorStatus::Connected,
            identity: Some(evidence),
            assigned_crtc: None,
        }],
    };
    let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
    assert!(plan.missing_outputs.is_empty());
    assert_eq!(
        plan.unresolved,
        vec![UnresolvedDisplayConnector::MissingCrtcAssignment {
            device: device_id,
            connector: DrmConnectorId::new(5),
        }]
    );
    assert_eq!(plan.retained.len(), 0);
    assert_eq!(registry.get(output.id()).unwrap().id(), output.id());
}

#[test]
fn disconnected_observation_becomes_candidate_not_immediate_retirement() {
    let mut registry = DisplayOutputRegistry::new();
    let mut runtime = device(0x13);
    let device_id = runtime.identity();
    let output = runtime
        .register_output(
            &mut registry,
            DrmConnectorId::new(6),
            DrmCrtcId::new(4),
            identity("/sys/gpu0#DP-2", "UNIT-6"),
        )
        .unwrap();
    let observation = DisplayTopologyObservation {
        observed_devices: vec![device_id],
        connectors: vec![DisplayConnectorObservation {
            device: device_id,
            connector: DrmConnectorId::new(6),
            status: DrmConnectorStatus::Disconnected,
            identity: None,
            assigned_crtc: None,
        }],
    };
    let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
    assert_eq!(
        plan.missing_outputs,
        vec![MissingDisplayOutput {
            output: output.id()
        }]
    );
    assert!(registry.get(output.id()).is_some());
}
