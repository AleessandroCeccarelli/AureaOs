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
