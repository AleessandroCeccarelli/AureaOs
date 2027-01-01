// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Premultiplied BGRA alpha composition.

use aurea_wayland::ShmFormat;

use crate::scene::SceneOpacity;

pub(super) fn blend_pixel(
    destination: &mut [u8],
    source: &[u8],
    format: ShmFormat,
    opacity: SceneOpacity,
) {
    let opacity = u32::from(opacity.thousandths());
    let source_alpha = if format.has_alpha() {
        u32::from(source[3])
    } else {
        255
    };
    let alpha = (source_alpha * opacity + 500) / 1000;
    let inverse_alpha = 255 - alpha;
    for channel in 0..3 {
        let premultiplied = (u32::from(source[channel]) * opacity + 500) / 1000;
        let behind = (u32::from(destination[channel]) * inverse_alpha + 127) / 255;
        destination[channel] = (premultiplied + behind).min(255) as u8;
    }
    destination[3] = 255;
}
