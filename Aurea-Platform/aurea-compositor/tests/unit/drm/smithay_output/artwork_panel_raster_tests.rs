// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::desktop_interaction::DesktopPanelKind;

use super::panel_density::{modal_panel_physical_width, raster_scale_for};
use super::snapshots::{fill_panel_rect, fill_rounded_panel_rect, panel_buffer_len};

fn pixel(pixels: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let o = (y * stride + x) * 4;
    [pixels[o], pixels[o + 1], pixels[o + 2], pixels[o + 3]]
}

#[test]
fn rectangle_fill_covers_the_same_reference_area_at_every_scale() {
    for scale in [1, 2, 4] {
        let mut pixels = vec![0_u8; panel_buffer_len(256, 160, scale)];
        fill_panel_rect(&mut pixels, 10, 20, 30, 40, [9, 8, 7, 255]);
        let stride = 256 * scale;
        assert_eq!(pixel(&pixels, stride, 10 * scale, 20 * scale), [9, 8, 7, 255]);
        assert_eq!(pixel(&pixels, stride, 30 * scale - 1, 40 * scale - 1), [9, 8, 7, 255]);
        assert_eq!(pixel(&pixels, stride, 30 * scale, 20 * scale), [0, 0, 0, 0]);
        assert_eq!(pixel(&pixels, stride, 10 * scale - 1, 20 * scale), [0, 0, 0, 0]);
    }
}

#[test]
fn settings_raster_uses_its_own_width_not_the_compact_stride() {
    let mut pixels = vec![0_u8; panel_buffer_len(960, 600, 2)];
    fill_panel_rect(&mut pixels, 900, 500, 910, 510, [1, 2, 3, 255]);
    assert_eq!(pixel(&pixels, 960 * 2, 900 * 2, 500 * 2), [1, 2, 3, 255]);
    assert_eq!(pixel(&pixels, 960 * 2, 899 * 2, 500 * 2), [0, 0, 0, 0]);
}

#[test]
fn rounded_fill_leaves_corners_open_and_the_middle_solid() {
    let mut pixels = vec![0_u8; panel_buffer_len(256, 160, 4)];
    fill_rounded_panel_rect(&mut pixels, 8, 8, 248, 152, 12, [200, 100, 50, 255]);
    let stride = 256 * 4;
    assert_eq!(pixel(&pixels, stride, 8 * 4, 8 * 4)[3], 0, "corner pixel stays empty");
    assert_eq!(pixel(&pixels, stride, 128 * 4, 80 * 4), [200, 100, 50, 255]);
    assert_eq!(pixel(&pixels, stride, 128 * 4, 8 * 4), [200, 100, 50, 255]);
}

#[test]
fn panel_density_covers_the_physical_width() {
    // A 1366-wide screen shows the compact modal panel at 75% (1024 px, capped to 960).
    let width = modal_panel_physical_width(DesktopPanelKind::Overview, 1366) as f32;
    assert_eq!(width, 960.0);
    assert!(raster_scale_for(DesktopPanelKind::Overview, width) as f32 * 256.0 >= width);
    // The Settings raster has a 960-unit reference width.
    let settings = modal_panel_physical_width(DesktopPanelKind::SystemSettings, 3840) as f32;
    assert_eq!(settings, 1280.0);
    assert_eq!(raster_scale_for(DesktopPanelKind::SystemSettings, settings), 2);
    // Never below 2, never unbounded, tolerant of bad input.
    assert_eq!(raster_scale_for(DesktopPanelKind::Overview, 10.0), 2);
    assert_eq!(raster_scale_for(DesktopPanelKind::Overview, 1.0e9), 8);
    assert_eq!(raster_scale_for(DesktopPanelKind::Overview, f32::NAN), 2);
}
