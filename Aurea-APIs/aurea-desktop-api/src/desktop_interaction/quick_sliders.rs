// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Brightness and volume sliders of the Dock Quick Settings panel.
//!
//! The Shell publishes the real levels read from the display and audio
//! services; a slider whose service is absent is `None` and is not drawn. The
//! compositor draws them, tracks a drag and reports the wanted level as a
//! request; the Shell applies it and publishes the level it reads back.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// The sliders, in the order they are stacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickSlider {
    Brightness,
    Volume,
}

impl QuickSlider {
    pub const ALL: [Self; 2] = [Self::Brightness, Self::Volume];

    const fn index(self) -> usize {
        match self {
            Self::Brightness => 0,
            Self::Volume => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickSliderState {
    /// 0 to 100.
    pub percent: u8,
    /// Only meaningful for the volume slider.
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickSlidersSnapshot {
    pub brightness: Option<QuickSliderState>,
    pub volume: Option<QuickSliderState>,
}

impl QuickSlidersSnapshot {
    pub fn state(&self, slider: QuickSlider) -> Option<QuickSliderState> {
        match slider {
            QuickSlider::Brightness => self.brightness,
            QuickSlider::Volume => self.volume,
        }
    }

    fn state_mut(&mut self, slider: QuickSlider) -> &mut Option<QuickSliderState> {
        match slider {
            QuickSlider::Brightness => &mut self.brightness,
            QuickSlider::Volume => &mut self.volume,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSliderRequest {
    Set(QuickSlider, u8),
    ToggleVolumeMute,
}

#[derive(Debug, Default)]
struct State {
    published: QuickSlidersSnapshot,
    /// Level the user is dragging to, shown until the Shell publishes the
    /// level it read back, so the knob does not jump while the change applies.
    wanted: [Option<u8>; 2],
    dragging: Option<QuickSlider>,
    requests: VecDeque<QuickSliderRequest>,
    revision: u64,
}

#[derive(Debug, Clone, Default)]
pub struct QuickSlidersController {
    state: Arc<Mutex<State>>,
}

impl QuickSlidersController {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shell side: the levels read from the services.
    pub fn publish(&self, mut snapshot: QuickSlidersSnapshot) {
        let mut state = self.lock();
        for slider in QuickSlider::ALL {
            if let Some(level) = snapshot.state_mut(slider) {
                level.percent = level.percent.min(100);
            }
        }
        // The Shell has caught up once nothing is being dragged or queued.
        if state.dragging.is_none() && state.requests.is_empty() {
            state.wanted = [None, None];
        }
        if state.published != snapshot {
            state.published = snapshot;
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// What to draw: published levels with a drag in progress applied.
    pub fn snapshot(&self) -> QuickSlidersSnapshot {
        let state = self.lock();
        let mut snapshot = state.published;
        for slider in QuickSlider::ALL {
            if let (Some(level), Some(wanted)) =
                (snapshot.state_mut(slider), state.wanted[slider.index()])
            {
                level.percent = wanted;
            }
        }
        snapshot
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    /// Whether a slider is currently available (the Shell published it).
    pub fn is_available(&self, slider: QuickSlider) -> bool {
        self.lock().published.state(slider).is_some()
    }

    pub fn dragging(&self) -> Option<QuickSlider> {
        self.lock().dragging
    }

    /// Compositor side: the pointer pressed a slider.
    pub fn begin_drag(&self, slider: QuickSlider) {
        let mut state = self.lock();
        if state.published.state(slider).is_some() {
            state.dragging = Some(slider);
            state.revision = state.revision.wrapping_add(1);
        }
    }

    pub fn end_drag(&self) {
        let mut state = self.lock();
        if state.dragging.take().is_some() {
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// Asks for a level. Repeated levels for one slider collapse into the
    /// latest, so a fast drag never queues up work.
    pub fn set_level(&self, slider: QuickSlider, percent: u8) {
        let percent = percent.min(100);
        let mut state = self.lock();
        if state.published.state(slider).is_none() || state.wanted[slider.index()] == Some(percent)
        {
            return;
        }
        state.wanted[slider.index()] = Some(percent);
        state.requests.retain(
            |request| !matches!(request, QuickSliderRequest::Set(other, _) if *other == slider),
        );
        state
            .requests
            .push_back(QuickSliderRequest::Set(slider, percent));
        state.revision = state.revision.wrapping_add(1);
    }

    pub fn toggle_volume_mute(&self) {
        let mut state = self.lock();
        if state.published.volume.is_some() {
            state
                .requests
                .push_back(QuickSliderRequest::ToggleVolumeMute);
        }
    }

    /// Shell side: the requests to apply, oldest first.
    pub fn take_requests(&self) -> Vec<QuickSliderRequest> {
        self.lock().requests.drain(..).collect()
    }
}
