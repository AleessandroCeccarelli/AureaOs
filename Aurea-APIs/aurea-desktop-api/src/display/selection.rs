// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Conservative, hardware-independent display-mode selection.
//!
//! This module selects only modes already reported by the active display
//! capability provider. It never invents refresh rates or infers VRR from
//! connector names or EDID marketing strings.

use super::{
    capabilities::DisplayDescriptor,
    modes::DisplayMode,
    policy::{
        ActiveRefreshStrategy, DisplayManagementMode, DisplayPolicyContext, DisplayRefreshPolicy,
    },
};

/// Why a display mode could not be selected safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayModeSelectionError {
    NoSupportedModes,
    ManualModeRequired,
    RequestedModeUnavailable,
}

/// A supported mode together with the refresh strategy selected for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayModeSelection {
    mode: DisplayMode,
    refresh_strategy: ActiveRefreshStrategy,
}

impl DisplayModeSelection {
    pub const fn mode(self) -> DisplayMode {
        self.mode
    }

    pub const fn refresh_strategy(self) -> ActiveRefreshStrategy {
        self.refresh_strategy
    }
}

/// Selects a mode from the display's verified mode list.
///
/// Manual management requires an exact mode supplied by the caller. Automatic
/// management chooses only from the provider's supported modes. VRR is chosen
/// only when the descriptor contains a verified effective range; otherwise
/// PreferVariable safely falls back to a fixed mode.
pub fn select_display_mode(
    display: &DisplayDescriptor,
    management_mode: DisplayManagementMode,
    requested_mode: Option<DisplayMode>,
    refresh_policy: DisplayRefreshPolicy,
    context: DisplayPolicyContext,
) -> Result<DisplayModeSelection, DisplayModeSelectionError> {
    if display.supported_modes.is_empty() {
        return Err(DisplayModeSelectionError::NoSupportedModes);
    }

    let mode = if management_mode == DisplayManagementMode::Manual {
        let requested = requested_mode.ok_or(DisplayModeSelectionError::ManualModeRequired)?;
        if !display.supported_modes.contains(&requested) {
            return Err(DisplayModeSelectionError::RequestedModeUnavailable);
        }
        requested
    } else {
        select_automatic_mode(display, refresh_policy, context)
            .ok_or(DisplayModeSelectionError::NoSupportedModes)?
    };

    let variable_refresh_usable = display
        .capabilities
        .variable_refresh
        .is_some_and(|range| mode.refresh_millihz() >= range.maximum_millihz());
    let refresh_strategy = match refresh_policy {
        DisplayRefreshPolicy::Automatic | DisplayRefreshPolicy::PreferVariable
            if variable_refresh_usable =>
        {
            ActiveRefreshStrategy::Variable
        }
        DisplayRefreshPolicy::Automatic
        | DisplayRefreshPolicy::PreferVariable
        | DisplayRefreshPolicy::Fixed => ActiveRefreshStrategy::Fixed,
    };

    Ok(DisplayModeSelection {
        mode,
        refresh_strategy,
    })
}

/// Chooses the highest-resolution mode, then a refresh rate appropriate for
/// the measured frame cadence. If the cadence is unknown, it prefers 60 Hz
/// when that exact rate is available; otherwise it uses the highest supported
/// refresh rate for an active/high-motion workload and the lowest for an idle
/// or battery-powered workload.
fn select_automatic_mode(
    display: &DisplayDescriptor,
    refresh_policy: DisplayRefreshPolicy,
    context: DisplayPolicyContext,
) -> Option<DisplayMode> {
    let maximum_area = display
        .supported_modes
        .iter()
        .map(|mode| u64::from(mode.width()) * u64::from(mode.height()))
        .max()?;

    let mut modes = display
        .supported_modes
        .iter()
        .copied()
        .filter(|mode| u64::from(mode.width()) * u64::from(mode.height()) == maximum_area)
        .collect::<Vec<_>>();
    modes.sort_by_key(|mode| mode.refresh_millihz());

    // A verified VRR envelope is usable only with a fixed mode whose maximum
    // refresh reaches the reported upper bound. If no such mode is present,
    // retain the safe fixed-refresh selection.
    if refresh_policy != DisplayRefreshPolicy::Fixed
        && let Some(range) = display.capabilities.variable_refresh
        && let Some(mode) = modes
            .iter()
            .copied()
            .find(|mode| mode.refresh_millihz() >= range.maximum_millihz())
    {
        return Some(mode);
    }

    if let Some(cadence) = context.frame_cadence_millihz {
        return modes
            .iter()
            .copied()
            .find(|mode| mode.refresh_millihz() >= cadence)
            .or_else(|| modes.last().copied());
    }

    if !context.on_battery && (context.fullscreen || context.animations_active) {
        return modes.last().copied();
    }

    modes
        .iter()
        .copied()
        .find(|mode| mode.refresh_millihz() == 60_000)
        .or_else(|| modes.first().copied())
}

#[cfg(test)]
#[path = "../../tests/unit/display/selection_tests.rs"]
mod tests;
