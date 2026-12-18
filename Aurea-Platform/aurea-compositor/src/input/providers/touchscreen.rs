// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Touchscreen contact samples preserving independent contact identities.

/// One normalized absolute contact event from a touchscreen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchscreenSample {
    Down { slot: u64, x: f64, y: f64 },
    Motion { slot: u64, x: f64, y: f64 },
    Up { slot: u64 },
    Cancel { slot: u64 },
    Frame,
}
