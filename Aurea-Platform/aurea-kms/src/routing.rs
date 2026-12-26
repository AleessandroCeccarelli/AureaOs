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
            select_crtc(
                &[crtc(2), crtc(7)],
                &[crtc(2), crtc(7)],
                Some(crtc(2)),
                &[crtc(2)]
            ),
            Some(crtc(7)),
        );
    }

    #[test]
    fn rejects_crtcs_outside_available_or_compatible_sets() {
        assert_eq!(
            select_crtc(&[crtc(2)], &[crtc(7)], Some(crtc(7)), &[]),
            None
        );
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
            Some(modifier) => plane
                .format_modifiers
                .contains(&(requested.format, modifier)),
            None => plane.formats.contains(&requested.format),
        };
        supported.then_some(plane.plane_id)
    })
}

#[cfg(test)]
mod scanout_selection_tests {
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
}

/// Connector input for deterministic multi-output CRTC allocation.
///
/// `clone_group` is an explicit user/policy decision. Sharing a CRTC is
/// permitted only by connectors in the same non-empty group and with exactly
/// matching display timings. No implicit mirroring is inferred from hardware.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KmsConnectorRouteCandidate {
    pub connector: aurea_drm::DrmConnectorId,
    pub encoders: Vec<crate::DrmEncoderRoutingObservation>,
    pub current_crtc: Option<DrmCrtcId>,
    pub mode: aurea_drm::DrmDisplayMode,
    pub clone_group: Option<u64>,
}

/// Result for one connector. A missing CRTC is a policy outcome, not a
/// fabricated fallback and not permission to alter the current scanout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsConnectorRouteAssignment {
    pub connector: aurea_drm::DrmConnectorId,
    pub encoder_id: Option<u32>,
    pub crtc: Option<DrmCrtcId>,
    /// Exact timing requested by the allocation candidate.
    pub mode: aurea_drm::DrmDisplayMode,
    /// Explicit clone policy carried through publication; never inferred later.
    pub clone_group: Option<u64>,
}

/// Invalid input to the multi-output allocator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsRouteAllocationError {
    DuplicateConnector(aurea_drm::DrmConnectorId),
    DuplicateAvailableCrtc(DrmCrtcId),
    InvalidCloneGroup {
        connector: aurea_drm::DrmConnectorId,
    },
}

/// Allocates routes without mutating KMS or the active route registry.
///
/// Existing compatible assignments are preferred. A CRTC can be shared only
/// by an explicit clone group whose members request identical timings.
/// Otherwise each CRTC is exclusive within this allocation pass. Connectors
/// are processed in connector-ID order and ties are resolved by CRTC then
/// encoder ID, making the result independent of caller vector ordering.
pub fn allocate_connector_routes(
    available_crtcs: &[DrmCrtcId],
    candidates: &[KmsConnectorRouteCandidate],
) -> Result<Vec<KmsConnectorRouteAssignment>, KmsRouteAllocationError> {
    use std::collections::{HashMap, HashSet};

    let mut available = HashSet::new();
    for crtc in available_crtcs {
        if !available.insert(*crtc) {
            return Err(KmsRouteAllocationError::DuplicateAvailableCrtc(*crtc));
        }
    }

    let mut seen = HashSet::new();
    for candidate in candidates {
        if candidate.clone_group == Some(0) {
            return Err(KmsRouteAllocationError::InvalidCloneGroup {
                connector: candidate.connector,
            });
        }
        if !seen.insert(candidate.connector) {
            return Err(KmsRouteAllocationError::DuplicateConnector(
                candidate.connector,
            ));
        }
    }

    let mut ordered: Vec<_> = candidates.iter().collect();
    ordered.sort_by_key(|candidate| candidate.connector);

    // CRTC -> (clone group, mode). None group means exclusive ownership.
    let mut occupied: HashMap<DrmCrtcId, (Option<u64>, aurea_drm::DrmDisplayMode)> = HashMap::new();
    let mut clone_routes: HashMap<u64, (DrmCrtcId, aurea_drm::DrmDisplayMode)> = HashMap::new();
    let mut assignments = Vec::with_capacity(ordered.len());

    for candidate in ordered {
        let required_clone_route = candidate
            .clone_group
            .and_then(|group| clone_routes.get(&group).copied());
        if let Some((_, existing_mode)) = required_clone_route {
            if existing_mode != candidate.mode {
                assignments.push(KmsConnectorRouteAssignment {
                    connector: candidate.connector,
                    encoder_id: None,
                    crtc: None,
                    mode: candidate.mode,
                    clone_group: candidate.clone_group,
                });
                continue;
            }
        }

        let mut choices = Vec::new();
        for encoder in &candidate.encoders {
            for crtc in &encoder.compatible_crtcs {
                if !available.contains(crtc) {
                    continue;
                }
                if let Some((required_crtc, _)) = required_clone_route {
                    if *crtc != required_crtc {
                        continue;
                    }
                }
                let current =
                    candidate.current_crtc == Some(*crtc) && encoder.current_crtc == Some(*crtc);
                choices.push((!current, *crtc, encoder.encoder_id));
            }
        }
        choices.sort_unstable();

        let selected = choices
            .into_iter()
            .find(|(_, crtc, _)| match occupied.get(crtc) {
                None => true,
                Some((Some(existing_group), existing_mode)) => {
                    candidate.clone_group == Some(*existing_group)
                        && *existing_mode == candidate.mode
                }
                Some((None, _)) => false,
            });

        let (encoder_id, crtc) = if let Some((_, crtc, encoder_id)) = selected {
            occupied
                .entry(crtc)
                .or_insert((candidate.clone_group, candidate.mode));
            if let Some(group) = candidate.clone_group {
                clone_routes.entry(group).or_insert((crtc, candidate.mode));
            }
            (Some(encoder_id), Some(crtc))
        } else {
            (None, None)
        };

        assignments.push(KmsConnectorRouteAssignment {
            connector: candidate.connector,
            encoder_id,
            crtc,
            mode: candidate.mode,
            clone_group: candidate.clone_group,
        });
    }

    Ok(assignments)
}

#[cfg(test)]
mod multi_route_tests {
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
}
