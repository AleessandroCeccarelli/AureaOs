// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings, context menu and power confirmation snapshots.

use super::*;

pub(crate) fn panel_dimmer_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 256;
    const ALPHA: u8 = 112;
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixel_chunks {
        *pixel = [0, 0, 0, ALPHA];
    }
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS panel dimmer is invalid: {error}"))
}

mod clipboard_privacy;
mod context_menu;
mod notifications_page;
mod power_labels;
mod settings;

pub(crate) use context_menu::*;
pub(crate) use power_labels::*;
pub(crate) use settings::*;
