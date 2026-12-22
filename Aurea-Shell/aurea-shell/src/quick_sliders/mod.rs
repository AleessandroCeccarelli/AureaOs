// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Quick Settings sliders: brightness and volume.
//!
//! The compositor draws the sliders and reports the level the user dragged to;
//! this service applies it to the display and audio services and publishes
//! the levels it reads back. A service that is missing (no backlight, no
//! `wpctl`) is published as absent, so its slider is not drawn at all. While
//! the panel is closed nothing is read.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use aurea_desktop_api::desktop_interaction::{
    QuickSlider, QuickSliderRequest, QuickSliderState, QuickSlidersController, QuickSlidersSnapshot,
};
use aurea_system_status::{BrightnessBackend, VolumeBackend};

use crate::hardware_keys::BRIGHTNESS_FLOOR;

/// How often the open panel re-reads the services, to follow changes made
/// elsewhere (hardware keys, other apps).
const REFRESH: Duration = Duration::from_secs(1);

pub struct QuickSlidersService {
    controller: QuickSlidersController,
    volume: Arc<dyn VolumeBackend>,
    display: Arc<dyn BrightnessBackend>,
    last_read: Mutex<Option<Instant>>,
}

impl QuickSlidersService {
    pub fn new(
        controller: QuickSlidersController,
        volume: Arc<dyn VolumeBackend>,
        display: Arc<dyn BrightnessBackend>,
    ) -> Self {
        Self {
            controller,
            volume,
            display,
            last_read: Mutex::new(None),
        }
    }

    /// Applies the requests, then publishes fresh levels when something was
    /// applied or the open panel is due a refresh.
    pub fn sync(&self, panel_open: bool, now: Instant) {
        let requests = self.controller.take_requests();
        let applied = !requests.is_empty();
        for request in requests {
            self.apply(request);
        }
        let mut last_read = self
            .last_read
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !panel_open {
            // Reopening the panel must show current levels at once.
            if !applied {
                *last_read = None;
                return;
            }
        } else if !applied && last_read.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        *last_read = Some(now);
        self.controller.publish(self.read());
    }

    fn apply(&self, request: QuickSliderRequest) {
        match request {
            QuickSliderRequest::Set(QuickSlider::Volume, percent) => {
                // Moving the slider of a muted output unmutes it.
                if self.volume.state().is_ok_and(|state| state.muted) {
                    let _ = self.volume.toggle_mute();
                }
                let _ = self.volume.set_percent(percent);
            }
            QuickSliderRequest::Set(QuickSlider::Brightness, percent) => {
                let _ = self.display.set_percent(percent.max(BRIGHTNESS_FLOOR));
            }
            QuickSliderRequest::ToggleVolumeMute => {
                let _ = self.volume.toggle_mute();
            }
        }
    }

    fn read(&self) -> QuickSlidersSnapshot {
        QuickSlidersSnapshot {
            brightness: self.display.state().ok().map(|state| QuickSliderState {
                percent: state.percent,
                muted: false,
            }),
            volume: self.volume.state().ok().map(|state| QuickSliderState {
                percent: state.percent,
                muted: state.muted,
            }),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/quick_sliders_tests.rs"]
mod tests;
