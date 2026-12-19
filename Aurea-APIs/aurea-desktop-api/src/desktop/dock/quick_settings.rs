// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Content-driven layout contract for the Dock Quick Settings panel.
//!
//! The Shell decides which modules are registered and their preferred content
//! heights. The compositor receives only ordered, technology-independent
//! geometry; it never owns service state or hardware actions.

use super::DockPresentationRect;

/// Stable identity for a replaceable Quick Settings module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockQuickSettingsModule {
    Brightness,
    NightShift,
    Volume,
    Network,
    Bluetooth,
    AirplaneMode,
    MediaPlayer,
}

/// One registered module and its preferred logical content height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockQuickSettingsModuleSpec {
    pub module: DockQuickSettingsModule,
    pub preferred_height: f32,
}

/// Content-driven panel geometry for one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct DockQuickSettingsLayout {
    /// Visible panel viewport. Width is never changed to fit its contents.
    pub bounds: DockPresentationRect,
    /// Full height required by the registered modules before viewport capping.
    pub content_height: f32,
    /// Current clamped offset into the vertical content, in logical pixels.
    pub scroll_offset: f32,
    /// Largest valid vertical content offset.
    pub max_scroll_offset: f32,
    /// True only while content is taller than the available viewport.
    pub requires_vertical_scroll: bool,
    /// Visible, viewport-clipped module rectangles in display order.
    /// Fully scrolled-out modules are omitted so they cannot receive input.
    pub modules: Vec<(DockQuickSettingsModule, DockPresentationRect)>,
}

impl DockQuickSettingsLayout {
    /// Lays out registered modules without scrolling.
    pub fn calculate(
        origin: (f32, f32),
        width: f32,
        available_height: f32,
        specs: &[DockQuickSettingsModuleSpec],
    ) -> Option<Self> {
        Self::calculate_with_scroll(origin, width, available_height, specs, 0.0)
    }

    /// Lays out modules at a fixed width and applies a clamped vertical offset.
    ///
    /// Height grows or shrinks with registered content. When content exceeds
    /// available output height, the viewport is capped and vertical scrolling
    /// becomes available. Module rectangles are clipped to that viewport,
    /// keeping hit testing and rendering inside the panel.
    pub fn calculate_with_scroll(
        origin: (f32, f32),
        width: f32,
        available_height: f32,
        specs: &[DockQuickSettingsModuleSpec],
        requested_scroll_offset: f32,
    ) -> Option<Self> {
        const HORIZONTAL_PADDING: f32 = 16.0;
        const TOP_PADDING: f32 = 16.0;
        const BOTTOM_PADDING: f32 = 16.0;
        const MODULE_GAP: f32 = 8.0;
        const MIN_MODULE_HEIGHT: f32 = 32.0;

        if !origin.0.is_finite()
            || !origin.1.is_finite()
            || !width.is_finite()
            || !available_height.is_finite()
            || !requested_scroll_offset.is_finite()
            || width <= HORIZONTAL_PADDING * 2.0
            || available_height <= TOP_PADDING + BOTTOM_PADDING
            || specs.is_empty()
            || specs.iter().enumerate().any(|(index, spec)| {
                !spec.preferred_height.is_finite()
                    || spec.preferred_height < MIN_MODULE_HEIGHT
                    || specs[..index]
                        .iter()
                        .any(|previous| previous.module == spec.module)
            })
        {
            return None;
        }

        let inner_width = width - HORIZONTAL_PADDING * 2.0;
        let gaps = MODULE_GAP * specs.len().saturating_sub(1) as f32;
        let modules_height = specs.iter().map(|spec| spec.preferred_height).sum::<f32>();
        let content_height = TOP_PADDING + modules_height + gaps + BOTTOM_PADDING;
        let viewport_height = content_height.min(available_height);
        let max_scroll_offset = (content_height - viewport_height).max(0.0);
        let scroll_offset = requested_scroll_offset.clamp(0.0, max_scroll_offset);
        let viewport = DockPresentationRect {
            x: origin.0,
            y: origin.1,
            width,
            height: viewport_height,
        };

        let mut content_y = origin.1 + TOP_PADDING - scroll_offset;
        let mut modules = Vec::with_capacity(specs.len());
        for spec in specs {
            let content_rect = DockPresentationRect {
                x: origin.0 + HORIZONTAL_PADDING,
                y: content_y,
                width: inner_width,
                height: spec.preferred_height,
            };
            let visible = Self::intersection(content_rect, viewport);
            if let Some(rect) = visible {
                modules.push((spec.module, rect));
            }
            content_y += spec.preferred_height + MODULE_GAP;
        }

        Some(Self {
            bounds: viewport,
            content_height,
            scroll_offset,
            max_scroll_offset,
            requires_vertical_scroll: max_scroll_offset > 0.0,
            modules,
        })
    }

    fn intersection(
        rect: DockPresentationRect,
        clip: DockPresentationRect,
    ) -> Option<DockPresentationRect> {
        let left = rect.x.max(clip.x);
        let top = rect.y.max(clip.y);
        let right = (rect.x + rect.width).min(clip.x + clip.width);
        let bottom = (rect.y + rect.height).min(clip.y + clip.height);
        (right > left && bottom > top).then_some(DockPresentationRect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}
