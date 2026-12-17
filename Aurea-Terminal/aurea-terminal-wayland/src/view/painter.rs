// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snapshot to ARGB pixels, owning the font backend.

use aurea_terminal_runtime::TerminalSessionId;
use aurea_terminal_screen::{TerminalRenderSnapshot, TerminalSelection};

use super::geometry::points_to_pixels;
use crate::chrome::{
    CHROME_HEIGHT, CHROME_ROW_PX, IconCache, MenuLayout, TabLayout, TabSpec, chrome_plan,
    decorate_chrome, paint_chrome_icons,
};
use crate::font_backend::{CellMetrics, FontBackend, FontBackendConfig, FontBackendError};
use crate::{
    FramePipelineError, RenderMetrics, RenderViewport, ShmPixelFormat, TerminalAppearance,
    TerminalFramePipeline, TextDirection,
};

/// Until the desktop appearance service is connected the chrome is light.
const FALLBACK_SYSTEM_IS_DARK: bool = false;

pub struct Painter {
    pipeline: TerminalFramePipeline<FontBackend>,
    metrics: CellMetrics,
    icons: IconCache,
}

impl Painter {
    pub fn new(font_points: f32) -> Result<Self, FontBackendError> {
        let backend = FontBackend::new(&FontBackendConfig {
            size_px: points_to_pixels(font_points),
            ..FontBackendConfig::default()
        })?;
        let metrics = backend.metrics();
        Ok(Self {
            pipeline: TerminalFramePipeline::with_shaper(
                backend,
                TerminalAppearance::System,
                FALLBACK_SYSTEM_IS_DARK,
            ),
            metrics,
            icons: IconCache::default(),
        })
    }

    pub fn metrics(&self) -> CellMetrics {
        self.metrics
    }

    /// Apply a new font size; returns the new cell metrics.
    pub fn set_font_points(&mut self, points: f32) -> Result<CellMetrics, FontBackendError> {
        self.metrics = self
            .pipeline
            .shaper_mut()
            .set_size_px(points_to_pixels(points))?;
        Ok(self.metrics)
    }

    /// Height in pixels of the menu and tab rows above the terminal grid.
    pub fn strip_height(&self) -> u32 {
        CHROME_HEIGHT
    }

    /// Placement of the tabs for a surface of `width` pixels.
    pub fn tab_layout(
        &self,
        tabs: &[TabSpec<TerminalSessionId>],
        width: u32,
    ) -> TabLayout<TerminalSessionId> {
        TabLayout::compute(tabs, (width / u32::from(self.metrics.cell_width)) as usize)
    }

    /// Render one frame as little-endian ARGB8888 bytes of `width` x `height`.
    pub fn paint(
        &mut self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        selection: Option<TerminalSelection>,
        tabs: &[TabSpec<TerminalSessionId>],
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, FramePipelineError> {
        self.pipeline.set_selection(selection);
        let strip_height = self.strip_height().min(height.saturating_sub(1));
        let metrics = RenderMetrics {
            width,
            height: height - strip_height,
            cell_width: self.metrics.cell_width,
            cell_height: self.metrics.cell_height,
            baseline: self.metrics.baseline,
        };
        let (_, _, bytes) = self.pipeline.render_shm_shaped(
            snapshot,
            viewport,
            metrics,
            ShmPixelFormat::Argb8888,
            TextDirection::LeftToRight,
        )?;
        let layout = self.tab_layout(tabs, width);
        let cell_width = u32::from(self.metrics.cell_width);
        let columns = (width / cell_width) as usize;
        let palette = self.pipeline.palette();
        let menu = MenuLayout::compute();
        let plan = chrome_plan(&menu, &layout, columns, palette);
        // Chrome rows are taller than terminal rows: center the text vertically.
        let inset = (CHROME_ROW_PX as u16).saturating_sub(self.metrics.cell_height) / 2;
        let chrome_metrics = RenderMetrics {
            height: strip_height.max(1),
            cell_height: CHROME_ROW_PX as u16,
            baseline: self.metrics.baseline + inset,
            ..metrics
        };
        let mut frame = self.pipeline.render_plan_shm_shaped(
            &plan,
            chrome_metrics,
            ShmPixelFormat::Argb8888,
            TextDirection::LeftToRight,
        )?;
        decorate_chrome(&mut frame, width, cell_width, &layout, palette);
        paint_chrome_icons(
            &mut frame,
            width,
            cell_width,
            &menu,
            &layout,
            palette,
            &mut self.icons,
        );
        frame.extend_from_slice(&bytes);
        Ok(frame)
    }
}
