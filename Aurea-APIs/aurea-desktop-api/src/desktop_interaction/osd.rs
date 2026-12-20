// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aurea System OSD: the short on-screen indicator for volume and brightness.
//!
//! Whoever changes the level (audio or display service, hardware keys) calls
//! [`OsdController::show`]; the compositor draws the indicator while it is
//! visible. Time is passed in so behavior is testable.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long the indicator stays fully visible after the last change.
pub const OSD_VISIBLE_FOR: Duration = Duration::from_millis(1600);
/// Fade-out time after it.
pub const OSD_FADE_FOR: Duration = Duration::from_millis(250);

/// What the indicator reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdKind {
    Volume,
    DisplayBrightness,
    KeyboardBrightness,
}

/// One level change to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OsdEvent {
    pub kind: OsdKind,
    /// 0 to 100; larger values are clamped.
    pub level_percent: u8,
    /// Only meaningful for volume.
    pub muted: bool,
}

/// What to draw right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OsdSnapshot {
    pub event: OsdEvent,
    /// 0.0 to 1.0, fading out at the end.
    pub opacity: f32,
}

#[derive(Debug, Default)]
struct OsdState {
    shown: Option<(OsdEvent, Instant)>,
    revision: u64,
}

/// Shared controller of the system OSD.
#[derive(Debug, Clone, Default)]
pub struct OsdController {
    state: Arc<Mutex<OsdState>>,
}

impl OsdController {
    fn lock(&self) -> std::sync::MutexGuard<'_, OsdState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shows (or refreshes) the indicator now.
    pub fn show(&self, event: OsdEvent) {
        self.show_at(event, Instant::now());
    }

    pub fn show_at(&self, mut event: OsdEvent, now: Instant) {
        event.level_percent = event.level_percent.min(100);
        let mut state = self.lock();
        state.shown = Some((event, now));
        state.revision = state.revision.wrapping_add(1);
    }

    /// The indicator to draw at `now`, or `None` once it has faded out.
    pub fn snapshot_at(&self, now: Instant) -> Option<OsdSnapshot> {
        let state = self.lock();
        let (event, since) = state.shown?;
        let age = now.saturating_duration_since(since);
        if age <= OSD_VISIBLE_FOR {
            return Some(OsdSnapshot {
                event,
                opacity: 1.0,
            });
        }
        let fading = age - OSD_VISIBLE_FOR;
        if fading >= OSD_FADE_FOR {
            return None;
        }
        Some(OsdSnapshot {
            event,
            opacity: 1.0 - fading.as_secs_f32() / OSD_FADE_FOR.as_secs_f32(),
        })
    }

    pub fn snapshot(&self) -> Option<OsdSnapshot> {
        self.snapshot_at(Instant::now())
    }

    /// Whether frames must keep being scheduled to finish the fade.
    pub fn is_active_at(&self, now: Instant) -> bool {
        self.snapshot_at(now).is_some()
    }

    /// Changes on every `show`.
    pub fn revision(&self) -> u64 {
        self.lock().revision
    }
}

/// OSD geometry: a rounded plate centered horizontally, lower than the
/// middle of the output.
pub mod layout {
    use crate::desktop::DockPresentationRect;

    pub const PLATE_WIDTH: f32 = 280.0;
    pub const PLATE_HEIGHT: f32 = 148.0;
    /// Center of the plate, as a fraction of the output height.
    pub const CENTER_Y_FRACTION: f32 = 0.68;
    pub const PADDING: f32 = 22.0;
    pub const ICON_SIZE: f32 = 56.0;
    pub const BAR_HEIGHT: f32 = 8.0;

    /// The plate for an output of `output_size` logical pixels.
    pub fn plate_rect(output_size: (f32, f32)) -> Option<DockPresentationRect> {
        let (width, height) = output_size;
        if !width.is_finite() || !height.is_finite() || width < PLATE_WIDTH || height < PLATE_HEIGHT
        {
            return None;
        }
        let y = (height * CENTER_Y_FRACTION - PLATE_HEIGHT / 2.0).clamp(0.0, height - PLATE_HEIGHT);
        Some(DockPresentationRect {
            x: (width - PLATE_WIDTH) / 2.0,
            y,
            width: PLATE_WIDTH,
            height: PLATE_HEIGHT,
        })
    }

    /// Icon, centered in the upper part of the plate.
    pub fn icon_rect(plate: DockPresentationRect) -> DockPresentationRect {
        DockPresentationRect {
            x: plate.x + (plate.width - ICON_SIZE) / 2.0,
            y: plate.y + PADDING,
            width: ICON_SIZE,
            height: ICON_SIZE,
        }
    }

    /// Level bar along the bottom of the plate.
    pub fn bar_rect(plate: DockPresentationRect) -> DockPresentationRect {
        DockPresentationRect {
            x: plate.x + PADDING,
            y: plate.y + plate.height - PADDING - BAR_HEIGHT,
            width: plate.width - 2.0 * PADDING,
            height: BAR_HEIGHT,
        }
    }

    /// Filled part of the bar for `level_percent`.
    pub fn bar_fill_rect(bar: DockPresentationRect, level_percent: u8) -> DockPresentationRect {
        DockPresentationRect {
            width: bar.width * f32::from(level_percent.min(100)) / 100.0,
            ..bar
        }
    }
}
