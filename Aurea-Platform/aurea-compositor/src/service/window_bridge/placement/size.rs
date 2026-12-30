// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The size of a new window.

use super::request::{DEFAULT_MAX_SIZE, DEFAULT_SIZE_PERCENT};

/// The size for a window in a work area of `work` (width, height): what the
/// client asked for, or the default share of the work area (capped); kept within the
/// client's maximum and minimum (a zero means no limit on that side); and
/// never larger than the work area, nor smaller than one pixel.
pub fn choose_size(
    requested: Option<(u32, u32)>,
    minimum: Option<(u32, u32)>,
    maximum: Option<(u32, u32)>,
    work: (u32, u32),
) -> (u32, u32) {
    let default = (
        share(work.0, DEFAULT_SIZE_PERCENT).min(DEFAULT_MAX_SIZE.0),
        share(work.1, DEFAULT_SIZE_PERCENT).min(DEFAULT_MAX_SIZE.1),
    );
    let (mut width, mut height) = requested.map_or(default, |(width, height)| {
        (
            if width == 0 { default.0 } else { width },
            if height == 0 { default.1 } else { height },
        )
    });
    if let Some((max_width, max_height)) = maximum {
        if max_width > 0 {
            width = width.min(max_width);
        }
        if max_height > 0 {
            height = height.min(max_height);
        }
    }
    if let Some((min_width, min_height)) = minimum {
        width = width.max(min_width);
        height = height.max(min_height);
    }
    (width.min(work.0).max(1), height.min(work.1).max(1))
}

fn share(length: u32, percent: u32) -> u32 {
    (u64::from(length) * u64::from(percent) / 100) as u32
}
