// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop::DockPresentationRect;
use crate::desktop_interaction::quick_tiles_layout::{
    MODULES_TOP, REFERENCE_HEIGHT, REFERENCE_WIDTH, panel_point, panel_rect, tile_at, tile_rect,
};
use crate::desktop_interaction::{
    QuickTile, QuickTileRequest, QuickTileState, QuickTilesController, QuickTilesSnapshot,
};

fn on(available: bool, on: bool) -> QuickTileState {
    QuickTileState { available, on }
}

#[test]
fn toggle_asks_for_the_opposite_and_ignores_unavailable_tiles() {
    let controller = QuickTilesController::default();
    assert!(controller.publish(QuickTilesSnapshot {
        do_not_disturb: on(true, false),
        airplane_mode: on(false, false),
    }));
    assert!(controller.toggle(QuickTile::DoNotDisturb));
    assert!(!controller.toggle(QuickTile::AirplaneMode));
    assert_eq!(
        controller.take_requests(),
        vec![QuickTileRequest::SetDoNotDisturb(true)]
    );
    controller.publish(QuickTilesSnapshot {
        do_not_disturb: on(true, true),
        airplane_mode: on(true, true),
    });
    controller.toggle(QuickTile::AirplaneMode);
    assert_eq!(
        controller.take_requests(),
        vec![QuickTileRequest::SetAirplaneMode(false)]
    );
}

#[test]
fn publish_reports_changes_only() {
    let controller = QuickTilesController::default();
    let snapshot = QuickTilesSnapshot {
        do_not_disturb: on(true, true),
        airplane_mode: on(true, false),
    };
    assert!(controller.publish(snapshot));
    assert!(!controller.publish(snapshot));
    assert_eq!(controller.revision(), 1);
}

#[test]
fn tiles_fit_the_panel_and_do_not_overlap() {
    let (a, b) = (
        tile_rect(QuickTile::DoNotDisturb),
        tile_rect(QuickTile::AirplaneMode),
    );
    assert!(a.x + a.width <= b.x);
    for tile in [a, b] {
        assert!(tile.x + tile.width <= REFERENCE_WIDTH - 8.0);
        assert!(tile.y + tile.height < MODULES_TOP);
    }
    const { assert!(MODULES_TOP < REFERENCE_HEIGHT); }
}

#[test]
fn clicks_map_through_the_panel_into_tiles() {
    let panel = panel_rect((1920.0, 1080.0), None);
    assert!(panel.width <= 420.0 && panel.x >= 16.0);
    let tile = tile_rect(QuickTile::AirplaneMode);
    let point = (
        panel.x + (tile.x + 4.0) * panel.width / REFERENCE_WIDTH,
        panel.y + (tile.y + 4.0) * panel.height / REFERENCE_HEIGHT,
    );
    let reference = panel_point(panel, point).unwrap();
    assert_eq!(tile_at(reference), Some(QuickTile::AirplaneMode));
    assert_eq!(panel_point(panel, (0.0, 0.0)), None);
}

#[test]
fn panel_sits_above_the_dock_and_inside_the_output() {
    let dock = DockPresentationRect {
        x: 600.0,
        y: 980.0,
        width: 720.0,
        height: 64.0,
    };
    let panel = panel_rect((1920.0, 1080.0), Some(dock));
    assert!(panel.y + panel.height < dock.y);
    let narrow = panel_rect((400.0, 700.0), None);
    assert!(narrow.x >= 16.0 || narrow.width <= 368.0);
}

#[test]
fn tile_glyph_sits_inside_its_tile_and_clear_of_the_text() {
    use crate::desktop_interaction::quick_tiles_layout::{
        TILE_TEXT_INSET, tile_icon_rect, tile_rect,
    };
    for tile in QuickTile::ALL {
        let (icon, plate) = (tile_icon_rect(tile), tile_rect(tile));
        assert!(icon.x >= plate.x && icon.x + icon.width <= plate.x + plate.width);
        assert!(icon.y >= plate.y && icon.y + icon.height <= plate.y + plate.height);
        assert!(icon.x + icon.width <= plate.x + TILE_TEXT_INSET);
    }
}
