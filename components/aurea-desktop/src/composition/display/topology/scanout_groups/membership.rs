// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact logical output membership binding for physical scanout groups.

use aurea_display::{
    DisplayPublishedResourcePreflight, DisplayScanoutGroupMembershipReplacement,
    DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError,
};

/// Produces complete membership replacements from exact publication bindings.
///
/// The underlying transition validates that every changed target route has one
/// matching output ID and generation, and that unchanged members still match
/// the current membership snapshot. No output identity is synthesized here.
pub(crate) fn prepare_membership_replacements(
    transition: &DisplayScanoutGroupTransition,
    preflight: &DisplayPublishedResourcePreflight,
) -> Result<
    Vec<DisplayScanoutGroupMembershipReplacement>,
    DisplayScanoutGroupTransitionError,
> {
    transition.prepare_membership_replacements(preflight)
}
