// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn event(
    event_type: u32,
    user_data: u64,
    seconds: u32,
    microseconds: u32,
    frame: u32,
    crtc: u32,
) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(DRM_EVENT_VBLANK_SIZE);
    bytes.extend_from_slice(&event_type.to_ne_bytes());
    bytes.extend_from_slice(&(DRM_EVENT_VBLANK_SIZE as u32).to_ne_bytes());
    bytes.extend_from_slice(&user_data.to_ne_bytes());
    bytes.extend_from_slice(&seconds.to_ne_bytes());
    bytes.extend_from_slice(&microseconds.to_ne_bytes());
    bytes.extend_from_slice(&frame.to_ne_bytes());
    bytes.extend_from_slice(&crtc.to_ne_bytes());
    bytes
}

#[test]
fn flip_complete_preserves_full_user_data_and_crtc_identity() {
    let bytes = event(DRM_EVENT_FLIP_COMPLETE, u64::MAX, 12, 345_678, 77, 9);
    assert_eq!(
        decode_kernel_events(&bytes).unwrap(),
        vec![KmsKernelEvent::PageFlip {
            user_data: u64::MAX,
            crtc_id: 9,
            frame_sequence: 77,
            timestamp: Duration::new(12, 345_678_000),
        }]
    );
}

#[test]
fn vblank_is_decoded_separately_and_never_as_flip_completion() {
    let bytes = event(DRM_EVENT_VBLANK, 42, 1, 2, 3, 4);
    assert_eq!(
        decode_kernel_events(&bytes).unwrap(),
        vec![KmsKernelEvent::Vblank {
            user_data: 42,
            crtc_id: 4,
            frame_sequence: 3,
            timestamp: Duration::new(1, 2_000),
        }]
    );
}

#[test]
fn concatenated_records_are_decoded_in_order() {
    let mut bytes = event(DRM_EVENT_VBLANK, 1, 0, 0, 1, 2);
    bytes.extend(event(DRM_EVENT_FLIP_COMPLETE, 2, 0, 0, 2, 2));
    let decoded = decode_kernel_events(&bytes).unwrap();
    assert_eq!(decoded.len(), 2);
    assert!(matches!(
        decoded[0],
        KmsKernelEvent::Vblank { user_data: 1, .. }
    ));
    assert!(matches!(
        decoded[1],
        KmsKernelEvent::PageFlip { user_data: 2, .. }
    ));
}

#[test]
fn unknown_event_payload_is_preserved_exactly() {
    let bytes = [99u32.to_ne_bytes(), 12u32.to_ne_bytes(), [1, 2, 3, 4]].concat();
    assert_eq!(
        decode_kernel_events(&bytes).unwrap(),
        vec![KmsKernelEvent::Unknown { payload: bytes }]
    );
}

#[test]
fn truncated_header_rejects_the_whole_batch() {
    assert_eq!(
        decode_kernel_events(&[1, 2, 3]),
        Err(KmsEventDecodeError::TruncatedHeader {
            offset: 0,
            remaining: 3
        })
    );
}

#[test]
fn truncated_record_rejects_the_whole_batch() {
    let bytes = [
        DRM_EVENT_FLIP_COMPLETE.to_ne_bytes().to_vec(),
        32u32.to_ne_bytes().to_vec(),
        vec![0; 8],
    ]
    .concat();
    assert_eq!(
        decode_kernel_events(&bytes),
        Err(KmsEventDecodeError::TruncatedRecord {
            offset: 0,
            length: 32,
            remaining: 16,
        })
    );
}

#[test]
fn known_event_with_wrong_size_is_rejected() {
    let mut bytes = event(DRM_EVENT_FLIP_COMPLETE, 1, 0, 0, 1, 1);
    bytes.truncate(28);
    bytes[4..8].copy_from_slice(&28u32.to_ne_bytes());
    assert_eq!(
        decode_kernel_events(&bytes),
        Err(KmsEventDecodeError::InvalidKnownRecordLength {
            event_type: DRM_EVENT_FLIP_COMPLETE,
            length: 28,
        })
    );
}

#[test]
fn invalid_microsecond_field_is_rejected() {
    let bytes = event(DRM_EVENT_FLIP_COMPLETE, 1, 0, 1_000_000, 1, 1);
    assert_eq!(
        decode_kernel_events(&bytes),
        Err(KmsEventDecodeError::InvalidKnownRecordLength {
            event_type: DRM_EVENT_FLIP_COMPLETE,
            length: 32,
        })
    );
}
