// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deterministic CRTC allocation policy owned by Aurea KMS.

use aurea_drm::DrmCrtcId;

/// Selects a compatible CRTC while preserving an existing valid route.
///
/// An already active CRTC wins when it is available, compatible and unused;
/// otherwise the first compatible, available, unused candidate is selected.
/// The function is pure: it performs no ioctl and retains no kernel handles.
pub fn select_crtc(
    available: &[DrmCrtcId],
    compatible: &[DrmCrtcId],
    current: Option<DrmCrtcId>,
    reserved: &[DrmCrtcId],
) -> Option<DrmCrtcId> {
    let usable = |candidate: DrmCrtcId| {
        available.contains(&candidate)
            && compatible.contains(&candidate)
            && !reserved.contains(&candidate)
    };

    current.filter(|candidate| usable(*candidate)).or_else(|| {
        available
            .iter()
            .copied()
            .find(|candidate| usable(*candidate))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crtc(raw: u32) -> DrmCrtcId {
        DrmCrtcId::new(raw)
    }

    #[test]
    fn keeps_a_valid_current_route() {
        assert_eq!(
            select_crtc(&[crtc(2), crtc(7)], &[crtc(7), crtc(2)], Some(crtc(7)), &[]),
            Some(crtc(7)),
        );
    }

    #[test]
    fn falls_back_to_first_available_compatible_crtc() {
        assert_eq!(
            select_crtc(&[crtc(2), crtc(7)], &[crtc(7), crtc(2)], None, &[]),
            Some(crtc(2)),
        );
    }

    #[test]
    fn never_reuses_a_reserved_crtc() {
        assert_eq!(
            select_crtc(&[crtc(2), crtc(7)], &[crtc(2), crtc(7)], Some(crtc(2)), &[crtc(2)]),
            Some(crtc(7)),
        );
    }

    #[test]
    fn rejects_crtcs_outside_available_or_compatible_sets() {
        assert_eq!(select_crtc(&[crtc(2)], &[crtc(7)], Some(crtc(7)), &[]), None);
    }
}


/// The scanout format/modifier required by a render allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScanoutFormat {
    pub format: u32,
    pub modifier: Option<u64>,
}

/// Capabilities of one candidate plane used for deterministic allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneScanoutCapabilities {
    pub plane_id: aurea_drm::DrmPlaneId,
    pub possible_crtcs_mask: u32,
    pub formats: Vec<u32>,
    pub format_modifiers: Vec<(u32, u64)>,
}

/// Selects a plane that can scan out the requested buffer on the selected CRTC.
///
/// A modifier-less allocation must appear in the GETPLANE format list. An
/// allocation with an explicit modifier must match an exact IN_FORMATS pair;
/// the legacy format list is not used as a fallback for explicit modifiers.
/// The first compatible candidate in caller-provided order wins.
pub fn select_scanout_plane(
    candidates: &[PlaneScanoutCapabilities],
    crtc_index: u32,
    requested: ScanoutFormat,
    reserved: &[aurea_drm::DrmPlaneId],
) -> Option<aurea_drm::DrmPlaneId> {
    if crtc_index >= u32::BITS {
        return None;
    }
    let crtc_bit = 1_u32 << crtc_index;
    candidates.iter().find_map(|plane| {
        if reserved.contains(&plane.plane_id) || plane.possible_crtcs_mask & crtc_bit == 0 {
            return None;
        }
        let supported = match requested.modifier {
            Some(modifier) => plane.format_modifiers.contains(&(requested.format, modifier)),
            None => plane.formats.contains(&requested.format),
        };
        supported.then_some(plane.plane_id)
    })
}

#[cfg(test)]
mod scanout_selection_tests {
    use super::*;
    use aurea_drm::DrmPlaneId;

    fn plane(id: u32, mask: u32, formats: &[u32], modifiers: &[(u32, u64)]) -> PlaneScanoutCapabilities {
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
            select_scanout_plane(&candidates, 0, ScanoutFormat { format: 0x34325258, modifier: None }, &[]),
            Some(DrmPlaneId::new(4)),
        );
    }

    #[test]
    fn explicit_modifier_requires_exact_advertised_pair() {
        let candidates = [plane(4, 0b01, &[0x34325258], &[(0x34325258, 9)])];
        assert_eq!(
            select_scanout_plane(&candidates, 0, ScanoutFormat { format: 0x34325258, modifier: Some(9) }, &[]),
            Some(DrmPlaneId::new(4)),
        );
        assert_eq!(
            select_scanout_plane(&candidates, 0, ScanoutFormat { format: 0x34325258, modifier: Some(10) }, &[]),
            None,
        );
    }

    #[test]
    fn does_not_use_legacy_format_list_for_explicit_modifier() {
        let candidates = [plane(4, 0b01, &[0x34325258], &[])];
        assert_eq!(
            select_scanout_plane(&candidates, 0, ScanoutFormat { format: 0x34325258, modifier: Some(0) }, &[]),
            None,
        );
    }

    #[test]
    fn rejects_reserved_or_crtc_incompatible_planes() {
        let candidates = [plane(4, 0b10, &[0x34325258], &[]), plane(5, 0b01, &[0x34325258], &[])];
        assert_eq!(
            select_scanout_plane(&candidates, 0, ScanoutFormat { format: 0x34325258, modifier: None }, &[DrmPlaneId::new(5)]),
            None,
        );
    }
}
