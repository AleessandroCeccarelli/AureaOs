// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{Rotation, ZoomMode};

/// Size of a page in device-independent pixels (1 pixel = 1/96 inch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

/// The area available to show a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

/// What the user is looking at: which page, how large, turned how far.
///
/// Pages are 0-based inside the core; the interface shows them 1-based.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
    page_count: usize,
    current: usize,
    zoom: ZoomMode,
    rotation: Rotation,
}

impl ViewState {
    /// A view of a document with `page_count` pages (at least one).
    pub fn new(page_count: usize) -> Self {
        Self {
            page_count: page_count.max(1),
            current: 0,
            zoom: ZoomMode::FitPage,
            rotation: Rotation::None,
        }
    }

    pub fn page_count(&self) -> usize {
        self.page_count
    }
    pub fn current_page(&self) -> usize {
        self.current
    }
    pub fn zoom(&self) -> ZoomMode {
        self.zoom
    }
    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    pub fn next_page(&mut self) -> bool {
        self.go_to(self.current + 1)
    }

    pub fn previous_page(&mut self) -> bool {
        self.current > 0 && self.go_to(self.current - 1)
    }

    /// Moves to `page`; returns false (and stays put) when it does not exist.
    pub fn go_to(&mut self, page: usize) -> bool {
        if page < self.page_count {
            self.current = page;
            true
        } else {
            false
        }
    }

    pub fn set_zoom(&mut self, zoom: ZoomMode) {
        self.zoom = match zoom {
            ZoomMode::Factor(factor) => ZoomMode::clamped(factor),
            other => other,
        };
    }

    /// Zooms in one step from the scale that is on screen now.
    pub fn zoom_in(&mut self, page: PageSize, viewport: Viewport) {
        let scale = self.scale(page, viewport);
        self.zoom = ZoomMode::clamped(ZoomMode::step_in(scale));
    }

    /// Zooms out one step from the scale that is on screen now.
    pub fn zoom_out(&mut self, page: PageSize, viewport: Viewport) {
        let scale = self.scale(page, viewport);
        self.zoom = ZoomMode::clamped(ZoomMode::step_out(scale));
    }

    pub fn rotate_clockwise(&mut self) {
        self.rotation = self.rotation.clockwise();
    }

    pub fn rotate_counter_clockwise(&mut self) {
        self.rotation = self.rotation.counter_clockwise();
    }

    /// The factor that maps page pixels to screen pixels right now,
    /// taking rotation into account. Never below `MIN_ZOOM`.
    pub fn scale(&self, page: PageSize, viewport: Viewport) -> f32 {
        let (width, height) = if self.rotation.swaps_axes() {
            (page.height, page.width)
        } else {
            (page.width, page.height)
        };
        if width <= 0.0 || height <= 0.0 {
            return 1.0;
        }
        let raw = match self.zoom {
            ZoomMode::ActualSize => 1.0,
            ZoomMode::Factor(factor) => factor,
            ZoomMode::FitWidth => viewport.width / width,
            ZoomMode::FitPage => (viewport.width / width).min(viewport.height / height),
        };
        if raw.is_finite() {
            raw.clamp(crate::MIN_ZOOM, crate::MAX_ZOOM)
        } else {
            1.0
        }
    }
}
