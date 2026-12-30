// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The pointer position and the displays it may move over.

/// A display's rectangle in compositor coordinates. Positions can be negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PointerArea {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The nearest point of this area to (`px`, `py`): the last addressable
    /// pixel on each side, so the point is always over the area.
    fn nearest(&self, px: f64, py: f64) -> (f64, f64) {
        let left = f64::from(self.x);
        let top = f64::from(self.y);
        let right = left + (f64::from(self.width) - 1.0).max(0.0);
        let bottom = top + (f64::from(self.height) - 1.0).max(0.0);
        (px.clamp(left, right), py.clamp(top, bottom))
    }
}

/// The pointer in compositor coordinates. It stays over the displays it was
/// given: leaving one display's edge into a gap puts it on the nearest
/// display. Without displays it cannot move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointerPosition {
    x: f64,
    y: f64,
    areas: Vec<PointerArea>,
}

impl PointerPosition {
    /// A single display of `width` by `height` at the origin.
    pub fn set_area(&mut self, width: u32, height: u32) {
        self.set_areas(vec![PointerArea::new(0, 0, width, height)]);
    }

    /// Sets the displays. The first time there are any, the pointer starts
    /// at the centre of the first; afterwards it stays where it is unless
    /// that point is no longer over a display.
    pub fn set_areas(&mut self, areas: Vec<PointerArea>) {
        let areas: Vec<PointerArea> = areas
            .into_iter()
            .filter(|area| area.width > 0 && area.height > 0)
            .collect();
        if self.areas.is_empty()
            && let Some(first) = areas.first()
        {
            self.x = f64::from(first.x) + f64::from(first.width) / 2.0;
            self.y = f64::from(first.y) + f64::from(first.height) / 2.0;
        }
        self.areas = areas;
        self.settle();
    }

    /// Moves by a relative amount. Non-finite deltas are ignored.
    pub fn move_by(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() && !self.areas.is_empty() {
            self.x += dx;
            self.y += dy;
            self.settle();
        }
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    /// The display the pointer is over.
    pub fn area_under(&self) -> Option<PointerArea> {
        self.areas.iter().copied().find(|area| {
            self.x >= f64::from(area.x)
                && self.y >= f64::from(area.y)
                && self.x < f64::from(area.x) + f64::from(area.width)
                && self.y < f64::from(area.y) + f64::from(area.height)
        })
    }

    pub fn areas(&self) -> &[PointerArea] {
        &self.areas
    }

    /// Puts the pointer on the nearest display when it is over none.
    fn settle(&mut self) {
        let mut best: Option<(f64, (f64, f64))> = None;
        for area in &self.areas {
            let point = area.nearest(self.x, self.y);
            let distance = (point.0 - self.x).powi(2) + (point.1 - self.y).powi(2);
            if best.is_none_or(|(nearest, _)| distance < nearest) {
                best = Some((distance, point));
            }
        }
        if let Some((_, (x, y))) = best {
            self.x = x;
            self.y = y;
        }
    }
}
