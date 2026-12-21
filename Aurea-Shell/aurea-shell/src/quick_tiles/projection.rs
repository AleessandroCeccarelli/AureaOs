// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure projection of service state into tile state.

use aurea_desktop_api::desktop_interaction::{QuickTileState, QuickTilesSnapshot};
use aurea_desktop_api::notifications::DoNotDisturbMode;

use super::radios::RadioReading;

/// Airplane mode is on when every radio is blocked. It is unavailable when
/// the machine has no radio, or when a hardware switch holds one blocked
/// (software could not turn it back on).
pub fn airplane_state(radios: &[RadioReading]) -> QuickTileState {
    if radios.is_empty() {
        return QuickTileState::default();
    }
    QuickTileState {
        available: !radios.iter().any(|radio| radio.hard_blocked),
        on: radios
            .iter()
            .all(|radio| radio.soft_blocked || radio.hard_blocked),
    }
}

/// `do_not_disturb` is `None` when the notification service cannot answer.
pub fn build_snapshot(
    do_not_disturb: Option<DoNotDisturbMode>,
    radios: &[RadioReading],
) -> QuickTilesSnapshot {
    QuickTilesSnapshot {
        do_not_disturb: QuickTileState {
            available: do_not_disturb.is_some(),
            on: do_not_disturb.is_some_and(|mode| mode != DoNotDisturbMode::Off),
        },
        airplane_mode: airplane_state(radios),
    }
}
