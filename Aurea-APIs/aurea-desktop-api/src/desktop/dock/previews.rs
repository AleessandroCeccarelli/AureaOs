// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-to-compositor contract for grouped Dock window previews.

use std::sync::Arc;

use super::{sample_cubic_bezier, windows::DockWindowId};
use crate::appearance::MotionStyle;

/// Renderer-independent metadata for one window in a Dock preview group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPreviewWindow {
    pub window_id: DockWindowId,
    pub title: String,
    /// Stable compositor-owned workspace identity.\n    pub workspace_id: u64,\n    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// Complete request for the currently hovered Dock application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPreviewSnapshot {
    pub app_id: String,
    pub windows: Vec<DockPreviewWindow>,
}

/// Canonical one-row geometry for a grouped Dock preview.
#[derive(Debug, Clone, PartialEq)]
pub struct DockPreviewPanelLayout {
    pub panel: super::DockPresentationRect,
    pub cards: Vec<super::DockPresentationRect>,
    /// Uniform scale applied to the designed panel and card dimensions.
    pub scale: f32,
}

impl DockPreviewPanelLayout {
    /// Computes the exact panel and card rectangles shared by rendering and input.
    /// Compact outputs scale the complete preview geometry down together, keeping
    /// the panel above the Dock without changing the one-row card arrangement.
    pub fn for_output(
        output_size: (f32, f32),
        dock_top: f32,
        anchor_x: f32,
        window_count: usize,
    ) -> Option<Self> {
        const CARD_WIDTH: f32 = 208.0;
        const CARD_HEIGHT: f32 = 142.0;
        const GAP: f32 = 10.0;
        const PADDING: f32 = 12.0;
        const HEADER: f32 = 34.0;
        const EDGE: f32 = 12.0;
        const PANEL_GAP: f32 = 12.0;
        const MAX_CARDS: usize = 8;
        const MIN_CARD_WIDTH: f32 = 120.0;
        const MIN_SCALE: f32 = 0.65;

        let (width, height) = output_size;
        if !width.is_finite()
            || !height.is_finite()
            || !dock_top.is_finite()
            || !anchor_x.is_finite()
            || width <= 0.0
            || height <= 0.0
            || dock_top <= 0.0
            || window_count == 0
        {
            return None;
        }

        // Preserve the designed dimensions on ordinary displays. On shorter
        // outputs, proportionally scale the entire panel so its top edge remains
        // visible instead of dropping previews altogether.
        let designed_height = PADDING * 2.0 + HEADER + CARD_HEIGHT;
        let available_height = dock_top - PANEL_GAP - EDGE;
        let scale = (available_height / designed_height).min(1.0);
        if !scale.is_finite() || scale < MIN_SCALE {
            return None;
        }

        let card_width_limit = CARD_WIDTH * scale;
        let card_height = CARD_HEIGHT * scale;
        let gap = GAP * scale;
        let padding = PADDING * scale;
        let header = HEADER * scale;
        let edge = EDGE * scale;
        let min_card_width = MIN_CARD_WIDTH * scale;
        let panel_gap = PANEL_GAP * scale;

        let available = width - edge * 2.0 - padding * 2.0;
        if available < min_card_width {
            return None;
        }
        let capacity = (((available + gap) / (min_card_width + gap)).floor() as usize).max(1);
        let count = window_count.min(MAX_CARDS).min(capacity);
        let card_width =
            card_width_limit.min((available - gap * count.saturating_sub(1) as f32) / count as f32);
        if card_width < min_card_width {
            return None;
        }

        let panel_width =
            padding * 2.0 + count as f32 * card_width + count.saturating_sub(1) as f32 * gap;
        let panel_height = padding * 2.0 + header + card_height;
        let x = (anchor_x - panel_width / 2.0).clamp(edge, (width - edge - panel_width).max(edge));
        let y = dock_top - panel_gap - panel_height;
        let panel = super::DockPresentationRect {
            x,
            y,
            width: panel_width,
            height: panel_height,
        };
        if y < edge || y + panel_height > height || !panel.is_valid() {
            return None;
        }
        let cards = (0..count)
            .map(|index| super::DockPresentationRect {
                x: x + padding + index as f32 * (card_width + gap),
                y: y + padding + header,
                width: card_width,
                height: card_height,
            })
            .collect();
        Some(Self {
            panel,
            cards,
            scale,
        })
    }
}

/// Sampled visibility of a grouped Dock preview.
#[derive(Debug, Clone, PartialEq)]
pub struct DockPreviewPresentation {
    pub snapshot: DockPreviewSnapshot,
    pub progress: f32,
    pub visible: bool,
    pub active: bool,
}

#[derive(Debug, Clone)]
struct DockPreviewState {
    snapshot: Option<DockPreviewSnapshot>,
    from: f32,
    to: f32,
    started: std::time::Instant,
    duration: std::time::Duration,
    easing: [f32; 4],
    entrance: MotionStyle,
    exit: MotionStyle,
}

impl Default for DockPreviewState {
    fn default() -> Self {
        Self {
            snapshot: None,
            from: 0.0,
            to: 0.0,
            started: std::time::Instant::now(),
            duration: std::time::Duration::ZERO,
            easing: [0.2, 0.0, 0.0, 1.0],
            entrance: MotionStyle {
                duration_ms: 180,
                easing: [0.1, 0.9, 0.2, 1.0],
            },
            exit: MotionStyle {
                duration_ms: 150,
                easing: [0.7, 0.0, 1.0, 0.5],
            },
        }
    }
}

/// Thread-safe latest preview request shared by Shell and compositor.
/// A dismissed preview remains retained until its shared visibility transition
/// reaches zero, allowing the renderer to animate the complete panel out.
#[derive(Debug, Clone, Default)]
pub struct DockPreviewController {
    state: Arc<std::sync::Mutex<DockPreviewState>>,
}

impl DockPreviewController {
    /// Publishes a preview request or begins its closing transition.
    /// Empty and duplicate window IDs are removed before publication.
    pub fn publish(&self, preview: Option<DockPreviewSnapshot>) -> bool {
        self.publish_at(preview, std::time::Instant::now())
    }

    /// Publishes against an explicit clock instant for deterministic transitions.
    fn publish_at(&self, preview: Option<DockPreviewSnapshot>, now: std::time::Instant) -> bool {
        let preview = preview.and_then(|mut preview| {
            let mut ids = std::collections::HashSet::new();
            preview
                .windows
                .retain(|window| ids.insert(window.window_id));
            (!preview.app_id.trim().is_empty() && !preview.windows.is_empty()).then_some(preview)
        });
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if (preview.as_ref() == state.snapshot.as_ref() && state.to > 0.0)
            || (preview.is_none() && state.to == 0.0)
        {
            return false;
        }
        // A preview request arriving while the panel is already opening or
        // open is a retarget, not a second entrance. Replace its live window
        // group without restarting the shared motion clock. This covers both
        // content changes within one app and quick pointer transfers between
        // running apps, avoiding a close/open flicker on rapid hover changes.
        if let Some(snapshot) = preview.as_ref()
            && state.to > 0.0
            && state.snapshot.is_some()
        {
            state.snapshot = Some(snapshot.clone());
            return true;
        }
        let current = Self::sample_progress(&state, now);
        if let Some(snapshot) = preview {
            state.snapshot = Some(snapshot);
            state.from = current;
            state.to = 1.0;
            state.started = now;
            state.duration =
                std::time::Duration::from_millis(u64::from(state.entrance.duration_ms));
            state.easing = state.entrance.easing;
        } else if state.snapshot.is_some() {
            state.from = current;
            state.to = 0.0;
            state.started = now;
            state.duration = std::time::Duration::from_millis(u64::from(state.exit.duration_ms));
            state.easing = state.exit.easing;
        }
        true
    }

    fn sample_progress(state: &DockPreviewState, now: std::time::Instant) -> f32 {
        if state.duration.is_zero() {
            return state.to;
        }
        let t = (now.saturating_duration_since(state.started).as_secs_f32()
            / state.duration.as_secs_f32())
        .clamp(0.0, 1.0);
        let eased = sample_cubic_bezier(t, state.easing);
        (state.from + (state.to - state.from) * eased).clamp(0.0, 1.0)
    }

    /// Applies the canonical Human Interfaces entrance and exit motion.
    /// Existing transitions settle immediately when reduced motion is enabled.
    pub fn set_motion_policy(&self, entrance: MotionStyle, exit: MotionStyle) -> bool {
        if !entrance
            .easing
            .iter()
            .chain(exit.easing.iter())
            .all(|value| value.is_finite())
            || entrance.easing[0] < 0.0
            || entrance.easing[0] > 1.0
            || entrance.easing[2] < 0.0
            || entrance.easing[2] > 1.0
            || exit.easing[0] < 0.0
            || exit.easing[0] > 1.0
            || exit.easing[2] < 0.0
            || exit.easing[2] > 1.0
        {
            return false;
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.entrance = entrance;
        state.exit = exit;
        if entrance.duration_ms == 0 && exit.duration_ms == 0 {
            let now = std::time::Instant::now();
            state.from = state.to;
            state.started = now;
            state.duration = std::time::Duration::ZERO;
        }
        true
    }

    /// Returns the retained preview and its sampled animation state.
    pub fn presentation(&self, now: std::time::Instant) -> Option<DockPreviewPresentation> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let progress = Self::sample_progress(&state, now);
        let active = !state.duration.is_zero()
            && now.saturating_duration_since(state.started) < state.duration;
        if !active && state.to == 0.0 {
            state.snapshot = None;
        }
        let snapshot = state.snapshot.clone()?;
        Some(DockPreviewPresentation {
            snapshot,
            progress,
            visible: progress > 0.001 || state.to > 0.0,
            active,
        })
    }

    /// Returns the currently retained preview, including its closing interval.
    pub fn snapshot(&self) -> Option<DockPreviewSnapshot> {
        self.presentation(std::time::Instant::now())
            .map(|value| value.snapshot)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock_previews_tests.rs"]
mod tests;
