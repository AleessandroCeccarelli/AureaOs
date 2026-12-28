// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_drm::DrmPlaneId;

fn plane(
    id: u32,
    mask: u32,
    formats: &[u32],
    modifiers: &[(u32, u64)],
) -> PlaneScanoutCapabilities {
    PlaneScanoutCapabilities {
        plane_id: DrmPlaneId::new(id),
        possible_crtcs_mask: mask,
        formats: formats.to_vec(),
        format_modifiers: modifiers.to_vec(),
    }
}

#[test]
fn selects_modifierless_format_on_compatible_crtc() {
    let candidates = [plane(4, 0b01, &[0x34325258], &[])];
    assert_eq!(
        select_scanout_plane(
            &candidates,
            0,
            ScanoutFormat {
                format: 0x34325258,
                modifier: None
            },
            &[]
        ),
        Some(DrmPlaneId::new(4)),
    );
}

#[test]
fn explicit_modifier_requires_exact_advertised_pair() {
    let candidates = [plane(4, 0b01, &[0x34325258], &[(0x34325258, 9)])];
    assert_eq!(
        select_scanout_plane(
            &candidates,
            0,
            ScanoutFormat {
                format: 0x34325258,
                modifier: Some(9)
            },
            &[]
        ),
        Some(DrmPlaneId::new(4)),
    );
    assert_eq!(
        select_scanout_plane(
            &candidates,
            0,
            ScanoutFormat {
                format: 0x34325258,
                modifier: Some(10)
            },
            &[]
        ),
        None,
    );
}

#[test]
fn does_not_use_legacy_format_list_for_explicit_modifier() {
    let candidates = [plane(4, 0b01, &[0x34325258], &[])];
    assert_eq!(
        select_scanout_plane(
            &candidates,
            0,
            ScanoutFormat {
                format: 0x34325258,
                modifier: Some(0)
            },
            &[]
        ),
        None,
    );
}

#[test]
fn rejects_reserved_or_crtc_incompatible_planes() {
    let candidates = [
        plane(4, 0b10, &[0x34325258], &[]),
        plane(5, 0b01, &[0x34325258], &[]),
    ];
    assert_eq!(
        select_scanout_plane(
            &candidates,
            0,
            ScanoutFormat {
                format: 0x34325258,
                modifier: None
            },
            &[DrmPlaneId::new(5)]
        ),
        None,
    );
}
