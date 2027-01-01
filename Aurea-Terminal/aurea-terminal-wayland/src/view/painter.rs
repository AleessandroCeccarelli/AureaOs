// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snapshot to ARGB pixels, owning the font backend.

use std::sync::Arc;

use aurea_font_client::{FontCatalogClient, FontCatalogWatch};

use crate::dropdown::{DropdownEntry, DropdownLayout, paint_dropdown};
use crate::overlay::{Overlay, paint_overlay};
use aurea_terminal_runtime::TerminalSessionId;
use aurea_terminal_screen::{SearchMatch, TerminalRenderSnapshot, TerminalSelection};

use super::geometry::{CONTENT_PAD_X, CONTENT_PAD_Y, content_area, points_to_pixels};
use super::scrollbar::paint_scrollbar;
use crate::chrome::{
    CHROME_FONT_PX, CHROME_HEIGHT, CaptionInteraction, IconCache, MenuLayout, TabLayout, TabSpec,
    paint_badge, paint_caption, paint_chrome,
};
use crate::font_backend::{CellMetrics, FontBackend, FontBackendConfig, FontBackendError, UiFont};
use crate::{
    FramePipelineError, RenderMetrics, RenderViewport, ShmPixelFormat, TerminalAppearance,
    TerminalFramePipeline, TerminalPalette, TextDirection,
};

/// Until the desktop appearance service is connected the chrome is light.
const FALLBACK_SYSTEM_IS_DARK: bool = false;

pub struct Painter {
    pipeline: TerminalFramePipeline<FontBackend>,
    metrics: CellMetrics,
    icons: IconCache,
    ui_font: Option<UiFont>,
    /// Integer output scale; logical pixels times `scale` are device pixels.
    scale: u32,
    font_points: f32,
    font_family: Option<String>,
    font_watch: FontCatalogWatch,
    font_generation: u64,
}

impl Painter {
    pub fn new(font_points: f32) -> Result<Self, FontBackendError> {
        Self::with_font_family(font_points, None)
    }

    /// Constructs both grid and chrome typography from one resolved family.
    pub fn with_font_family(
        font_points: f32,
        font_family: Option<String>,
    ) -> Result<Self, FontBackendError> {
        let font_client = Arc::new(
            FontCatalogClient::session().map_err(|_| FontBackendError::NoMonospaceFont)?,
        );
        let font_watch = FontCatalogWatch::start(Arc::clone(&font_client))
            .map_err(|_| FontBackendError::NoMonospaceFont)?;
        let font_snapshot = font_watch.snapshot();
        let backend = FontBackend::with_snapshot(&FontBackendConfig {
            family: font_family.clone(),
            size_px: points_to_pixels(font_points),
            ..FontBackendConfig::default()
        }, font_snapshot.as_ref())?;
        let metrics = backend.metrics();
        let mut pipeline = TerminalFramePipeline::with_shaper(
            backend,
            TerminalAppearance::System,
            FALLBACK_SYSTEM_IS_DARK,
        );
        pipeline.set_cursor_drawn(false);
        let ui_font = Some(UiFont::with_snapshot(
            CHROME_FONT_PX,
            1,
            font_family.as_deref(),
            font_snapshot.as_ref(),
        )?);
        Ok(Self {
            pipeline,
            metrics,
            icons: IconCache::default(),
            ui_font,
            scale: 1,
            font_points,
            font_family,
            font_generation: font_snapshot.generation().0,
            font_watch,
        })
    }

    /// Switch to a new integer output scale; returns the new cell metrics.
    pub fn set_scale(&mut self, scale: u32) -> Result<CellMetrics, FontBackendError> {
        self.scale = scale.max(1);
        self.icons = IconCache::default();
        let snapshot = self.font_watch.snapshot();
        self.ui_font = Some(UiFont::with_snapshot(
            CHROME_FONT_PX,
            self.scale,
            self.font_family.as_deref(),
            snapshot.as_ref(),
        )?);
        self.set_font_points(self.font_points)
    }

    /// Applies a newly resolved system family to grid and chrome together.
    /// The caller marks the view dirty and recomputes terminal geometry.
    pub fn set_font_family(
        &mut self,
        family_name: Option<String>,
    ) -> Result<CellMetrics, FontBackendError> {
        let snapshot = self.font_watch.snapshot();
        let backend = FontBackend::with_snapshot(&FontBackendConfig {
            family: family_name.clone(),
            size_px: points_to_pixels(self.font_points) * self.scale as f32,
            ..FontBackendConfig::default()
        }, snapshot.as_ref())?;
        let metrics = backend.metrics();
        let ui_font = UiFont::with_snapshot(
            CHROME_FONT_PX,
            self.scale,
            family_name.as_deref(),
            snapshot.as_ref(),
        )?;
        *self.pipeline.shaper_mut() = backend;
        self.ui_font = Some(ui_font);
        self.font_family = family_name;
        self.font_generation = snapshot.generation().0;
        self.metrics = metrics;
        Ok(metrics)
    }

    pub fn metrics(&self) -> CellMetrics {
        self.metrics
    }

    /// Apply a new font size; returns the new cell metrics.
    pub fn set_font_points(&mut self, points: f32) -> Result<CellMetrics, FontBackendError> {
        self.font_points = points;
        self.metrics = self
            .pipeline
            .shaper_mut()
            .set_size_px(points_to_pixels(points) * self.scale as f32)?;
        Ok(self.metrics)
    }

    /// Geometry of a dropdown anchored at `anchor`, measured with the UI font.
    pub fn dropdown_layout(&self, entries: &[DropdownEntry], anchor: (u32, u32)) -> DropdownLayout {
        match &self.ui_font {
            Some(font) => DropdownLayout::compute(entries, anchor, |text| font.measure(text)),
            None => DropdownLayout::compute(entries, anchor, |text| text.len() as f32 * 8.0),
        }
    }

    /// Draw an open dropdown over a finished frame.
    pub fn paint_dropdown(
        &mut self,
        bytes: &mut [u8],
        width: u32,
        layout: &DropdownLayout,
        entries: &[DropdownEntry],
        hovered: Option<usize>,
    ) {
        if let Some(font) = self.ui_font.as_mut() {
            paint_dropdown(
                bytes,
                (width, self.scale),
                self.pipeline.palette(),
                layout,
                entries,
                hovered,
                (font, &mut self.icons),
            );
        }
    }

    /// Switch between the Light and Dark palettes.
    pub fn set_system_dark(&mut self, dark: bool) {
        self.pipeline
            .set_shaped_appearance(TerminalAppearance::System, dark);
    }

    /// Canvas colour scheme for the next frames.
    pub fn set_color_scheme(&mut self, scheme: aurea_terminal_runtime::TerminalColorScheme) {
        self.pipeline.set_color_scheme(scheme);
    }

    /// Whether the dark palette is active.
    #[cfg(test)]
    pub fn is_dark(&self) -> bool {
        self.pipeline.is_system_dark()
    }

    /// Theme palette for the current appearance.
    pub fn palette(&self) -> TerminalPalette {
        self.pipeline.palette()
    }

    /// Highlight search matches in the next frames.
    pub fn set_search(&mut self, matches: Vec<SearchMatch>, current: Option<usize>) {
        self.pipeline.set_search(matches, current);
    }

    /// Draw a text pill over the content, top-right corner at `corner` (logical).
    pub fn paint_badge(&mut self, bytes: &mut [u8], width: u32, text: &str, corner: (u32, u32)) {
        if let Some(font) = self.ui_font.as_mut() {
            paint_badge(
                bytes,
                (width, self.scale),
                self.pipeline.palette(),
                font,
                text,
                corner,
            );
        }
    }

    /// Draw the window controls over a finished frame.
    pub fn paint_caption(&mut self, bytes: &mut [u8], width: u32, interaction: CaptionInteraction) {
        paint_caption(
            bytes,
            (width, self.scale),
            self.pipeline.palette(),
            interaction,
            &mut self.icons,
        );
    }

    /// Draw the open overlay over a finished frame.
    pub fn paint_overlay(&mut self, bytes: &mut [u8], size: (u32, u32), overlay: &Overlay) {
        if let Some(font) = self.ui_font.as_mut() {
            paint_overlay(
                bytes,
                size,
                self.scale,
                self.pipeline.palette(),
                overlay,
                font,
                &mut self.icons,
            );
        }
    }

    /// Height in logical pixels of the menu and tab rows above the grid.
    pub fn strip_height(&self) -> u32 {
        CHROME_HEIGHT
    }

    /// The same height in device pixels.
    pub fn strip_height_px(&self) -> u32 {
        CHROME_HEIGHT * self.scale
    }

    /// Placement of the tabs for a surface of `width` logical pixels.
    pub fn tab_layout(
        &self,
        tabs: &[TabSpec<TerminalSessionId>],
        width: u32,
    ) -> TabLayout<TerminalSessionId> {
        TabLayout::compute(tabs, width as f32)
    }

    /// Placement of the menu groups, measured with the UI font.
    pub fn menu_layout(&self) -> MenuLayout {
        match &self.ui_font {
            Some(font) => MenuLayout::compute(|label| font.measure(label)),
            None => MenuLayout::compute(|label| label.len() as f32 * 8.0),
        }
    }

    /// Rebuilds both grid and chrome typography at a frame boundary when
    /// the session publishes a newer complete font catalog generation.
    pub(super) fn refresh_font_catalog(&mut self) -> bool {
        let snapshot = self.font_watch.snapshot();
        if snapshot.generation().0 <= self.font_generation {
            return false;
        }
        let backend = FontBackend::with_snapshot(
            &FontBackendConfig {
                family: self.font_family.clone(),
                size_px: points_to_pixels(self.font_points) * self.scale as f32,
                ..FontBackendConfig::default()
            },
            snapshot.as_ref(),
        );
        let ui_font = UiFont::with_snapshot(
            CHROME_FONT_PX,
            self.scale,
            self.font_family.as_deref(),
            snapshot.as_ref(),
        );
        let (Ok(backend), Ok(ui_font)) = (backend, ui_font) else {
            // Keep the last known-good renderer. A later catalog generation
            // can trigger another replacement without exposing partial state.
            return false;
        };
        self.metrics = backend.metrics();
        *self.pipeline.shaper_mut() = backend;
        self.ui_font = Some(ui_font);
        self.font_generation = snapshot.generation().0;
        self.icons = IconCache::default();
        true
    }

    /// Render one frame as little-endian ARGB8888 bytes of device `width` x `height`.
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
        let k = self.scale;
        let strip_height = self.strip_height_px().min(height.saturating_sub(1));
        let (grid_width, grid_height) = content_area(width, height, strip_height, k);
        let (pad_x, pad_y) = (CONTENT_PAD_X * k, CONTENT_PAD_Y * k);
        let metrics = RenderMetrics {
            width: grid_width.max(1),
            height: grid_height.max(1),
            cell_width: self.metrics.cell_width,
            cell_height: self.metrics.cell_height,
            baseline: self.metrics.baseline,
        };
        let (_, _, grid) = self.pipeline.render_shm_shaped(
            snapshot,
            viewport,
            metrics,
            ShmPixelFormat::Argb8888,
            TextDirection::LeftToRight,
        )?;
        let palette = self.pipeline.palette();
        let layout = self.tab_layout(tabs, width / k);
        let menu = self.menu_layout();
        let mut frame = vec![0u8; (width * strip_height * 4) as usize];
        paint_chrome(
            &mut frame,
            (width, k),
            palette,
            &menu,
            &layout,
            self.ui_font.as_mut(),
            &mut self.icons,
        );
        let background = palette.terminal_background;
        let pixel = [background.blue, background.green, background.red, 255];
        let row_bytes = (metrics.width * 4) as usize;
        let side = |frame: &mut Vec<u8>| {
            for _ in 0..pad_x {
                frame.extend_from_slice(&pixel);
            }
        };
        let blank_rows = |frame: &mut Vec<u8>, rows: u32| {
            for _ in 0..rows * width {
                frame.extend_from_slice(&pixel);
            }
        };
        blank_rows(&mut frame, pad_y);
        for row in grid.chunks(row_bytes) {
            side(&mut frame);
            frame.extend_from_slice(row);
            side(&mut frame);
        }
        // Whatever the grid does not cover (rounding) is background too.
        let expected = (width * height * 4) as usize;
        let filler = expected.saturating_sub(frame.len()) / 4;
        for _ in 0..filler {
            frame.extend_from_slice(&pixel);
        }
        frame.truncate(expected);
        paint_scrollbar(
            &mut frame,
            width,
            k,
            ((strip_height + pad_y) / k, height.saturating_sub(pad_y) / k),
            (
                viewport.first_row,
                viewport.visible_rows,
                snapshot.total_rows(),
            ),
            palette.text_secondary,
        );
        Ok(frame)
    }
}
