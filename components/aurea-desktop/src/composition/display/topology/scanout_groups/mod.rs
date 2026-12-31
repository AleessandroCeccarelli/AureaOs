// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Group-aware scanout transition planning for physical CRTC owners.

mod manager;
mod membership;
mod transition;

pub(crate) use manager::DisplayScanoutGroupCoordinator;
pub(crate) use membership::{
    prepare_membership_replacements, prepare_membership_replacements_from_outputs,
};
pub(crate) use transition::prepare_group_transition;
