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
    pub bounds: DockPresentationRect,
    pub content_height: f32,
    pub requires_vertical_scroll: bool,
    pub modules: Vec<(DockQuickSettingsModule, DockPresentationRect)>,
}

impl DockQuickSettingsLayout {
    /// Lays out the registered modules at a caller-selected fixed width.
    ///
    /// Height grows with the modules actually registered. Only when the
    /// content exceeds the available output height is the viewport capped
    /// and vertical scrolling requested. Removing a module immediately
    /// releases its height; no empty placeholder is retained.
    pub fn calculate(
        origin: (f32, f32),
        width: f32,
        available_height: f32,
        specs: &[DockQuickSettingsModuleSpec],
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
            || width <= HORIZONTAL_PADDING * 2.0
            || available_height <= TOP_PADDING + BOTTOM_PADDING
            || specs.iter().any(|spec| {
                !spec.preferred_height.is_finite()
                    || spec.preferred_height < MIN_MODULE_HEIGHT
            })
        {
            return None;
        }

        let inner_width = width - HORIZONTAL_PADDING * 2.0;
        let gaps = MODULE_GAP * specs.len().saturating_sub(1) as f32;
        let modules_height = specs.iter().map(|spec| spec.preferred_height).sum::<f32>();
        let content_height = TOP_PADDING + modules_height + gaps + BOTTOM_PADDING;
        let viewport_height = content_height.min(available_height);
        let mut y = origin.1 + TOP_PADDING;
        let mut modules = Vec::with_capacity(specs.len());
        for spec in specs {
            let rect = DockPresentationRect {
                x: origin.0 + HORIZONTAL_PADDING,
                y,
                width: inner_width,
                height: spec.preferred_height,
            };
            modules.push((spec.module, rect));
            y += spec.preferred_height + MODULE_GAP;
        }

        Some(Self {
            bounds: DockPresentationRect {
                x: origin.0,
                y: origin.1,
                width,
                height: viewport_height,
            },
            content_height,
            requires_vertical_scroll: content_height > available_height,
            modules,
        })
    }
}
