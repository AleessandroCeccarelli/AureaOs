// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Canonical geometry and hit testing for the Aurea Shield Settings page.
//!
//! Coordinates use the shared 960 × 600 System Settings content space. The
//! compositor must use these same rectangles for drawing and pointer input.

use crate::desktop::DockPresentationRect;
use super::{ShieldProtectionProfile, ShieldSettingsPageSnapshot};

const LEFT: f32 = 324.0;
const RIGHT: f32 = 916.0;

const fn rect(x: f32, y: f32, width: f32, height: f32) -> DockPresentationRect {
    DockPresentationRect { x, y, width, height }
}

/// Main protection preference row.
pub const fn protection_row() -> DockPresentationRect {
    rect(LEFT, 104.0, RIGHT - LEFT, 76.0)
}

/// Switch target for the main protection preference.
pub const fn protection_switch() -> DockPresentationRect {
    rect(RIGHT - 72.0, 130.0, 44.0, 22.0)
}

/// Profile selector group.
pub const fn profile_group() -> DockPresentationRect {
    rect(LEFT, 214.0, RIGHT - LEFT, 88.0)
}

/// One of the three profile choices.
pub const fn profile_option(profile: ShieldProtectionProfile) -> DockPresentationRect {
    let width = (RIGHT - LEFT - 24.0) / 3.0;
    let index = match profile {
        ShieldProtectionProfile::Essential => 0.0,
        ShieldProtectionProfile::Balanced => 1.0,
        ShieldProtectionProfile::Advanced => 2.0,
    };
    rect(LEFT + index * (width + 12.0), 250.0, width, 42.0)
}

/// Effective runtime status surface.
pub const fn status_panel() -> DockPresentationRect {
    rect(LEFT, 326.0, RIGHT - LEFT, 76.0)
}

/// Optional error message surface.
pub const fn error_panel() -> DockPresentationRect {
    rect(LEFT, 418.0, RIGHT - LEFT, 64.0)
}

/// Stable keyboard and accessibility focus targets for the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageControl {
    ProtectionSwitch,
    EssentialProfile,
    BalancedProfile,
    AdvancedProfile,
}

/// Canonical tab order. Informational status and error panels are not controls.
pub const FOCUS_ORDER: [ShieldSettingsPageControl; 4] = [
    ShieldSettingsPageControl::ProtectionSwitch,
    ShieldSettingsPageControl::EssentialProfile,
    ShieldSettingsPageControl::BalancedProfile,
    ShieldSettingsPageControl::AdvancedProfile,
];

/// Returns the canonical hit rectangle for a focusable control.
pub const fn control_bounds(
    control: ShieldSettingsPageControl,
) -> DockPresentationRect {
    match control {
        ShieldSettingsPageControl::ProtectionSwitch => protection_switch(),
        ShieldSettingsPageControl::EssentialProfile => {
            profile_option(ShieldProtectionProfile::Essential)
        }
        ShieldSettingsPageControl::BalancedProfile => {
            profile_option(ShieldProtectionProfile::Balanced)
        }
        ShieldSettingsPageControl::AdvancedProfile => {
            profile_option(ShieldProtectionProfile::Advanced)
        }
    }
}

/// Returns whether a control is currently operable from the published snapshot.
pub const fn control_enabled(
    control: ShieldSettingsPageControl,
    snapshot: ShieldSettingsPageSnapshot,
) -> bool {
    if !snapshot.available
        || snapshot.operation == super::ShieldSettingsPageOperation::Applying
    {
        return false;
    }
    match control {
        ShieldSettingsPageControl::ProtectionSwitch => true,
        ShieldSettingsPageControl::EssentialProfile => {
            snapshot.preferences.profile() != ShieldProtectionProfile::Essential
        }
        ShieldSettingsPageControl::BalancedProfile => {
            snapshot.preferences.profile() != ShieldProtectionProfile::Balanced
        }
        ShieldSettingsPageControl::AdvancedProfile => {
            snapshot.preferences.profile() != ShieldProtectionProfile::Advanced
        }
    }
}

/// Returns the requested action only for enabled, non-busy controls.
pub fn hit_test(
    point: (f32, f32),
    snapshot: ShieldSettingsPageSnapshot,
) -> Option<super::ShieldSettingsPageRequest> {
    if !snapshot.available || snapshot.operation == super::ShieldSettingsPageOperation::Applying {
        return None;
    }
    if protection_switch().contains(point) {
        return Some(super::ShieldSettingsPageRequest::SetEnabled(
            !snapshot.preferences.is_enabled(),
        ));
    }
    for profile in [
        ShieldProtectionProfile::Essential,
        ShieldProtectionProfile::Balanced,
        ShieldProtectionProfile::Advanced,
    ] {
        if profile_option(profile).contains(point) && profile != snapshot.preferences.profile() {
            return Some(super::ShieldSettingsPageRequest::SetProfile(profile));
        }
    }
    None
}
