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
#[path = "../tests/unit/routing_tests.rs"]
mod tests;

/// The scanout format/modifier required by a render allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScanoutFormat {
    pub format: u32,
    pub modifier: Option<u64>,
}

/// Kernel-defined role of a DRM plane, read from its immutable `type` property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrmPlaneType {
    Overlay,
    Primary,
    Cursor,
    Unknown(u64),
}

impl DrmPlaneType {
    /// Maps the Linux DRM plane-type property value without guessing unknown values.
    pub const fn from_raw(value: u64) -> Self {
        match value {
            0 => Self::Overlay,
            1 => Self::Primary,
            2 => Self::Cursor,
            other => Self::Unknown(other),
        }
    }
}

/// Capabilities of one candidate plane, including its immutable kernel role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneScanoutCapabilities {
    pub plane_id: aurea_drm::DrmPlaneId,
    pub plane_type: DrmPlaneType,
    pub possible_crtcs_mask: u32,
    pub formats: Vec<u32>,
    pub format_modifiers: Vec<(u32, u64)>,
}

/// Selects a plane that can scan out the requested buffer on the selected CRTC.
///
/// A modifier-less allocation must appear in the GETPLANE format list. An
/// allocation with an explicit modifier must match an exact IN_FORMATS pair;
/// the legacy format list is not used as a fallback for explicit modifiers.
/// Candidates of any other plane role are ignored. The first compatible
/// candidate of the required role in caller-provided order wins.
pub fn select_scanout_plane(
    candidates: &[PlaneScanoutCapabilities],
    crtc_index: u32,
    requested: ScanoutFormat,
    required_type: DrmPlaneType,
    reserved: &[aurea_drm::DrmPlaneId],
) -> Option<aurea_drm::DrmPlaneId> {
    if crtc_index >= u32::BITS {
        return None;
    }
    let crtc_bit = 1_u32 << crtc_index;
    candidates.iter().find_map(|plane| {
        if plane.plane_type != required_type
            || reserved.contains(&plane.plane_id)
            || plane.possible_crtcs_mask & crtc_bit == 0
        {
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
#[path = "../tests/unit/routing_scanout_selection_tests.rs"]
mod scanout_selection_tests;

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
#[path = "../tests/unit/routing_multi_route_tests.rs"]
mod multi_route_tests;
