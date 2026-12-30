// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Where a window of a given size goes.

use crate::WindowGeometry;

use super::request::CASCADE_STEP;

/// The top-left corner that centres a window of `size` in `area`. A window
/// larger than the area is anchored at the area's origin on that axis.
pub(crate) fn centered(area: WindowGeometry, size: (u32, u32)) -> Option<(i32, i32)> {
    Some((
        area.x.checked_add(offset(area.size.width, size.0))?,
        area.y.checked_add(offset(area.size.height, size.1))?,
    ))
}

/// The position for the next window of an application whose previous window
/// is at `previous`: centred when there is none, else offset by the cascade
/// step. When the offset window would leave the area, the cascade starts
/// again at the area's top-left corner.
pub(crate) fn cascade_position(
    area: WindowGeometry,
    size: (u32, u32),
    previous: Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    let Some((x, y)) = previous else {
        return centered(area, size);
    };
    let next = (
        x.saturating_add(CASCADE_STEP),
        y.saturating_add(CASCADE_STEP),
    );
    if fits(area, next, size) {
        Some(next)
    } else {
        Some((area.x, area.y))
    }
}

/// The position of a dialog: centred on its parent, then moved so it stays
/// inside `area` as far as its size allows.
pub(crate) fn dialog_position(
    parent: WindowGeometry,
    area: WindowGeometry,
    size: (u32, u32),
) -> Option<(i32, i32)> {
    let (x, y) = centered(parent, size)?;
    Some((
        keep_inside(x, size.0, area.x, area.size.width),
        keep_inside(y, size.1, area.y, area.size.height),
    ))
}

fn offset(outer: u32, inner: u32) -> i32 {
    i32::try_from(outer.saturating_sub(inner) / 2).unwrap_or(0)
}

fn fits(area: WindowGeometry, (x, y): (i32, i32), size: (u32, u32)) -> bool {
    i64::from(x) >= i64::from(area.x)
        && i64::from(y) >= i64::from(area.y)
        && i64::from(x) + i64::from(size.0) <= i64::from(area.x) + i64::from(area.size.width)
        && i64::from(y) + i64::from(size.1) <= i64::from(area.y) + i64::from(area.size.height)
}

fn keep_inside(start: i32, length: u32, area_start: i32, area_length: u32) -> i32 {
    let end_limit = i64::from(area_start) + i64::from(area_length) - i64::from(length);
    let clamped = i64::from(start).min(end_limit).max(i64::from(area_start));
    i32::try_from(clamped).unwrap_or(area_start)
}
