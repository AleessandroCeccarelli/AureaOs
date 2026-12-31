// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact logical output membership binding for physical scanout groups.

use aurea_display::{
    DisplayScanoutGroupMembershipReplacement,
    DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError, DisplayTargetRoute,
    DisplayOutputId,
};

/// Produces complete membership replacements from exact publication bindings.
///
/// The underlying transition validates that every changed target route has one
/// matching output ID and generation, and that unchanged members still match
/// the current membership snapshot. No output identity is synthesized here.
pub(crate) fn prepare_membership_replacements(
    transition: &DisplayScanoutGroupTransition,
    bindings: &[(DisplayTargetRoute, DisplayOutputId, u64)],
) -> Result<
    Vec<DisplayScanoutGroupMembershipReplacement>,
    DisplayScanoutGroupTransitionError,
> {
    transition.prepare_membership_replacements_from_bindings(bindings)
}
