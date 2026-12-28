// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn device_generation_must_advance_after_deactivation() {
    let mut authority = KmsGenerationAuthority::new();
    authority.activate_device(1).unwrap();
    assert_eq!(
        authority.activate_device(2),
        Err(KmsGenerationError::DeviceAlreadyActive)
    );
    authority.deactivate_device(1).unwrap();
    assert_eq!(
        authority.activate_device(1),
        Err(KmsGenerationError::DeviceGenerationNotMonotonic)
    );
    authority.activate_device(2).unwrap();
}

#[test]
fn device_cannot_deactivate_while_outputs_remain_active() {
    let mut authority = KmsGenerationAuthority::new();
    authority.activate_device(1).unwrap();
    authority.register_output(10, 20).unwrap();
    assert_eq!(
        authority.deactivate_device(1),
        Err(KmsGenerationError::OutputsStillActive)
    );
}

#[test]
fn output_generation_advances_when_logical_output_is_recreated() {
    let mut authority = KmsGenerationAuthority::new();
    authority.activate_device(1).unwrap();
    let first = authority.register_output(10, 20).unwrap();
    authority.retire_output(10, first.generation).unwrap();
    let second = authority.register_output(10, 20).unwrap();
    assert_eq!(first.generation, 1);
    assert_eq!(second.generation, 2);
}

#[test]
fn stale_output_retirement_cannot_remove_new_generation() {
    let mut authority = KmsGenerationAuthority::new();
    authority.activate_device(1).unwrap();
    let first = authority.register_output(10, 20).unwrap();
    assert_eq!(
        authority.retire_output(10, first.generation + 1),
        Err(KmsGenerationError::OutputGenerationMismatch {
            output_id: 10,
            expected: first.generation,
            actual: first.generation + 1,
        })
    );
    assert_eq!(authority.active_output(10), Some(first));
}

#[test]
fn submission_validation_checks_device_output_and_crtc_generations() {
    let mut authority = KmsGenerationAuthority::new();
    authority.activate_device(4).unwrap();
    let output = authority.register_output(99, 12).unwrap();
    let target_id = KmsPresentationTargetId::from_raw(77).unwrap();
    let target = authority
        .register_presentation_target(target_id, 12)
        .unwrap();
    let valid = KmsPendingSubmission {
        token: crate::KmsSubmissionToken::from_kernel_user_data(7).unwrap(),
        device_generation: 4,
        output_id: output.output_id,
        output_generation: output.generation,
        presentation_target: target_id,
        presentation_target_generation: target.generation,
        crtc_id: output.crtc_id,
        submission_sequence: 1,
    };
    assert_eq!(authority.validate_submission(&valid), Ok(()));

    let mut stale = valid;
    stale.device_generation = 3;
    assert_eq!(
        authority.validate_submission(&stale),
        Err(KmsGenerationError::DeviceGenerationMismatch {
            expected: 4,
            actual: 3
        })
    );
    stale = valid;
    stale.output_generation += 1;
    assert!(matches!(
        authority.validate_submission(&stale),
        Err(KmsGenerationError::OutputGenerationMismatch { .. })
    ));
    stale = valid;
    stale.crtc_id = 13;
    assert_eq!(
        authority.validate_submission(&stale),
        Err(KmsGenerationError::CrtcMismatch {
            expected: 12,
            actual: 13
        })
    );

    stale = valid;
    stale.presentation_target_generation += 1;
    assert_eq!(
        authority.validate_submission(&stale),
        Err(KmsGenerationError::PresentationTargetGenerationMismatch {
            target_id: target_id.raw(),
            expected: target.generation,
            actual: target.generation + 1,
        })
    );

    stale = valid;
    stale.presentation_target = KmsPresentationTargetId::from_raw(78).unwrap();
    assert_eq!(
        authority.validate_submission(&stale),
        Err(KmsGenerationError::PresentationTargetNotActive {
            target_id: stale.presentation_target.raw(),
        })
    );
}
