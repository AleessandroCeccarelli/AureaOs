// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Monotonic millisecond clock for protocol-facing input event timestamps.

use std::{
    sync::OnceLock,
    time::Instant,
};

/// Shared monotonic clock for input events delivered during one process lifetime.
///
/// Wayland input timestamps use wrapping 32-bit milliseconds. Keeping the
/// epoch in AureaOS input services avoids coupling event timing to a compositor
/// framework and gives every input adapter the same time domain.
pub struct InputEventClock;

impl InputEventClock {
    /// Returns elapsed monotonic milliseconds, truncated to the Wayland u32 domain.
    pub fn now_millis() -> u32 {
        static EPOCH: OnceLock<Instant> = OnceLock::new();
        EPOCH
            .get_or_init(Instant::now)
            .elapsed()
            .as_millis() as u32
    }
}
