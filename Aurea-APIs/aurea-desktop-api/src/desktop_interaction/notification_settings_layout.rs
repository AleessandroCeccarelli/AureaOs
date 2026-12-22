// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry of the "Notifications" settings page, in the 960 x 600 panel
//! space shared by every System Settings page, plus its hit testing. Drawing
//! and pointer input both use these rectangles.

use crate::desktop::DockPresentationRect;

const LEFT: f32 = 324.0;
const RIGHT: f32 = 916.0;

const fn rect(x: f32, y: f32, width: f32, height: f32) -> DockPresentationRect {
    DockPresentationRect {
        x,
        y,
        width,
        height,
    }
}

/// Do Not Disturb row.
pub const fn dnd_row() -> DockPresentationRect {
    rect(LEFT, 104.0, RIGHT - LEFT, 64.0)
}

/// The switch inside the Do Not Disturb row.
pub const fn dnd_switch() -> DockPresentationRect {
    rect(RIGHT - 74.0, 104.0 + 22.0, 44.0, 20.0)
}

/// Push server row.
pub const fn server_row() -> DockPresentationRect {
    rect(LEFT, 180.0, RIGHT - LEFT, 64.0)
}

/// Editable address field inside the push server row.
pub const fn server_field() -> DockPresentationRect {
    let row = server_row();
    rect(RIGHT - 296.0, row.y + 16.0, 266.0, 32.0)
}

/// Heading above the registered applications.
pub const fn apps_heading() -> DockPresentationRect {
    rect(LEFT, 258.0, RIGHT - LEFT, 22.0)
}

const APP_ROW_HEIGHT: f32 = 44.0;
const APP_ROW_GAP: f32 = 6.0;

/// Row of the `index`-th registered application.
pub const fn app_row(index: usize) -> DockPresentationRect {
    rect(
        LEFT,
        288.0 + index as f32 * (APP_ROW_HEIGHT + APP_ROW_GAP),
        RIGHT - LEFT,
        APP_ROW_HEIGHT,
    )
}

/// "Remove" button inside an application row.
pub const fn app_remove_button(index: usize) -> DockPresentationRect {
    let row = app_row(index);
    rect(row.x + row.width - 104.0, row.y + 8.0, 90.0, 28.0)
}

/// What a point of the page hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationSettingsHit {
    DoNotDisturb,
    PushServerField,
    RemoveApp(usize),
}

/// Hit testing for a page showing `app_count` registered applications and,
/// when `push_available` is false, no push controls.
pub fn hit_test(
    point: (f32, f32),
    app_count: usize,
    push_available: bool,
) -> Option<NotificationSettingsHit> {
    if dnd_row().contains(point) {
        return Some(NotificationSettingsHit::DoNotDisturb);
    }
    if !push_available {
        return None;
    }
    if server_field().contains(point) {
        return Some(NotificationSettingsHit::PushServerField);
    }
    (0..app_count.min(super::SETTINGS_MAX_PUSH_APPS))
        .find(|index| app_remove_button(*index).contains(point))
        .map(NotificationSettingsHit::RemoveApp)
}
