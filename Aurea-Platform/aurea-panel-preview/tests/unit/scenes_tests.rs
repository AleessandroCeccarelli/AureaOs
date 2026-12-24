// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

/// The compositor loads its UI font from the installed image; these scenes
/// need it too, so a developer machine without it skips instead of failing.
fn fonts_installed() -> bool {
    std::path::Path::new("/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf").exists()
}

#[test]
fn osd_level_bar_shows_translucent_track_beside_the_fill() {
    if !fonts_installed() {
        return;
    }
    let frame = osd_scene(
        DesktopTheme::Dark,
        OsdKind::Volume,
        30,
        false,
        DEFAULT_RASTER,
    )
    .unwrap();
    let plate = osd_layout::plate_rect((OUTPUT.0 as f32, OUTPUT.1 as f32)).unwrap();
    let bar = osd_layout::bar_rect(plate);
    let y = (bar.y + bar.height / 2.0) as usize;
    let filled = frame.pixel((bar.x + 6.0) as usize, y);
    let track = frame.pixel((bar.x + bar.width - 20.0) as usize, y);
    // The fill is nearly white; the track must read as a dim overlay on the
    // dark plate, not as another white bar (the premultiplied-alpha mistake).
    assert!(filled[0] > 200, "fill should be bright, was {filled:?}");
    assert!(track[0] < 140, "track should stay dim, was {track:?}");
}

#[test]
fn toast_scene_draws_every_card_and_the_clear_all_button() {
    if !fonts_installed() {
        return;
    }
    let background = Frame::wallpaper(OUTPUT.0, OUTPUT.1, DesktopTheme::Light);
    let frame = toast_scene(DesktopTheme::Light, Locale::Italian, None, DEFAULT_RASTER).unwrap();
    let counts = [2, 0, 2, 0];
    let layout = stack_layout((OUTPUT.0 as f32, OUTPUT.1 as f32), &counts);
    assert_eq!(layout.cards.len(), 4);
    for card in &layout.cards {
        let (x, y) = ((card.card.x + 40.0) as usize, (card.card.y + 4.0) as usize);
        assert_ne!(
            frame.pixel(x, y),
            background.pixel(x, y),
            "card missing at {x},{y}"
        );
    }
    let clear = layout.clear_all.expect("four cards offer clear all");
    let (x, y) = (
        (clear.x + 6.0) as usize,
        (clear.y + clear.height / 2.0) as usize,
    );
    assert_ne!(frame.pixel(x, y), background.pixel(x, y));
}
