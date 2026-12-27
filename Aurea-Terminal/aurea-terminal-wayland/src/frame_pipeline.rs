// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal frame pipeline
// Copyright (C) 2026 Alessandro Ceccarelli

//! End-to-end CPU frame pipeline from application snapshots to SHM-ready bytes.
//! The font backend is injected; this layer owns palette, viewport and sizing.

use aurea_terminal_runtime::TerminalColorScheme;
use aurea_terminal_screen::{SearchMatch, TerminalRenderSnapshot, TerminalSelection};

use crate::match_overlay::apply_matches;
use crate::selection_overlay::apply_selection;
use crate::{
    Color, GlyphRasterizer, RenderError, RenderMetrics, RenderViewport, ShmBufferLayout,
    ShmPixelFormat, SoftwareFrame, SoftwareRenderer, TerminalAppearance, TerminalPalette,
    TerminalRenderPlan, TextDirection, TextShaper,
};

#[derive(Debug)]
pub enum FramePipelineError {
    Render(RenderError),
    Buffer(crate::BufferError),
}

impl std::fmt::Display for FramePipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Render(error) => write!(f, "terminal render: {error:?}"),
            Self::Buffer(error) => write!(f, "terminal SHM conversion: {error:?}"),
        }
    }
}

impl std::error::Error for FramePipelineError {}

impl From<RenderError> for FramePipelineError {
    fn from(error: RenderError) -> Self {
        Self::Render(error)
    }
}
impl From<crate::BufferError> for FramePipelineError {
    fn from(error: crate::BufferError) -> Self {
        Self::Buffer(error)
    }
}

/// Owns the CPU renderer and resolves one consistent appearance per frame.
pub struct TerminalFramePipeline<R> {
    renderer: SoftwareRenderer<R>,
    appearance: TerminalAppearance,
    system_is_dark: bool,
    scheme: TerminalColorScheme,
    selection: Option<TerminalSelection>,
    search: (Vec<SearchMatch>, Option<usize>),
    /// Whether the renderer paints the cursor; the view can draw its own.
    cursor_drawn: bool,
}

impl<R> TerminalFramePipeline<R> {
    /// Matches highlighted in the next frames, with the focused one.
    pub fn set_cursor_drawn(&mut self, drawn: bool) {
        self.cursor_drawn = drawn;
    }

    pub fn set_search(&mut self, matches: Vec<SearchMatch>, current: Option<usize>) {
        self.search = (matches, current);
    }

    pub fn is_system_dark(&self) -> bool {
        self.system_is_dark
    }

    /// Palette resolved for the current appearance.
    pub fn palette(&self) -> TerminalPalette {
        self.appearance
            .palette(self.system_is_dark)
            .with_scheme(self.scheme)
    }

    /// Canvas colour scheme used from the next frame on.
    pub fn set_color_scheme(&mut self, scheme: TerminalColorScheme) {
        self.scheme = scheme;
    }

    /// Selection highlighted in the next frames; `None` clears it.
    pub fn set_selection(&mut self, selection: Option<TerminalSelection>) {
        self.selection = selection;
    }

    fn plan_for(
        &self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
    ) -> TerminalRenderPlan {
        let palette: TerminalPalette = self.palette();
        let mut plan = TerminalRenderPlan::from_snapshot(snapshot, viewport, palette);
        if !self.cursor_drawn {
            plan.cursor = None;
        }
        if !self.search.0.is_empty() {
            let accent = palette.accent;
            let soft = Color::rgb(
                mix(accent.red, palette.terminal_background.red),
                mix(accent.green, palette.terminal_background.green),
                mix(accent.blue, palette.terminal_background.blue),
            );
            apply_matches(
                &mut plan,
                &self.search.0,
                self.search.1,
                (soft, accent, Color::rgb(255, 255, 255)),
            );
        }
        if let Some(selection) = self.selection {
            apply_selection(
                &mut plan,
                selection,
                palette.terminal_selection,
                palette.terminal_selection_text,
            );
        }
        plan
    }
}

impl<R: GlyphRasterizer> TerminalFramePipeline<R> {
    pub fn new(rasterizer: R, appearance: TerminalAppearance, system_is_dark: bool) -> Self {
        Self {
            renderer: SoftwareRenderer::new(rasterizer),
            appearance,
            system_is_dark,
            scheme: TerminalColorScheme::default(),
            selection: None,
            search: (Vec::new(), None),
            cursor_drawn: true,
        }
    }

    pub fn set_appearance(&mut self, appearance: TerminalAppearance, system_is_dark: bool) {
        self.appearance = appearance;
        self.system_is_dark = system_is_dark;
    }

    pub fn render_snapshot(
        &mut self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        metrics: RenderMetrics,
    ) -> Result<SoftwareFrame, FramePipelineError> {
        let plan = self.plan_for(snapshot, viewport);
        Ok(self.renderer.render(&plan, metrics)?)
    }

    pub fn render_shm(
        &mut self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        metrics: RenderMetrics,
        format: ShmPixelFormat,
    ) -> Result<(SoftwareFrame, ShmBufferLayout, Vec<u8>), FramePipelineError> {
        let frame = self.render_snapshot(snapshot, viewport, metrics)?;
        let layout = ShmBufferLayout::new(frame.width, frame.height, format)?;
        let bytes = layout.encode_frame(&frame)?;
        Ok((frame, layout, bytes))
    }
}

/// Row/run shaping entry points for the production text backend.
///
/// Kept separate from the prototype grapheme pipeline so the application can
/// migrate without changing the screen snapshot, palette or SHM contracts.
impl<S: TextShaper> TerminalFramePipeline<S> {
    /// Mutable access to the text shaper, for font size changes between frames.
    pub fn shaper_mut(&mut self) -> &mut S {
        self.renderer.rasterizer_mut()
    }

    pub fn with_shaper(shaper: S, appearance: TerminalAppearance, system_is_dark: bool) -> Self {
        Self {
            renderer: SoftwareRenderer::new(shaper),
            appearance,
            system_is_dark,
            scheme: TerminalColorScheme::default(),
            selection: None,
            search: (Vec::new(), None),
            cursor_drawn: true,
        }
    }

    pub fn set_shaped_appearance(&mut self, appearance: TerminalAppearance, system_is_dark: bool) {
        self.appearance = appearance;
        self.system_is_dark = system_is_dark;
    }

    pub fn render_snapshot_shaped(
        &mut self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        metrics: RenderMetrics,
        direction: TextDirection,
    ) -> Result<SoftwareFrame, FramePipelineError> {
        let plan = self.plan_for(snapshot, viewport);
        Ok(self.renderer.render_shaped(&plan, metrics, direction)?)
    }

    /// Render a prebuilt plan (window chrome) to SHM-ready bytes.
    pub fn render_plan_shm_shaped(
        &mut self,
        plan: &TerminalRenderPlan,
        metrics: RenderMetrics,
        format: ShmPixelFormat,
        direction: TextDirection,
    ) -> Result<Vec<u8>, FramePipelineError> {
        let frame = self.renderer.render_shaped(plan, metrics, direction)?;
        let layout = ShmBufferLayout::new(frame.width, frame.height, format)?;
        Ok(layout.encode_frame(&frame)?)
    }

    pub fn render_shm_shaped(
        &mut self,
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        metrics: RenderMetrics,
        format: ShmPixelFormat,
        direction: TextDirection,
    ) -> Result<(SoftwareFrame, ShmBufferLayout, Vec<u8>), FramePipelineError> {
        let frame = self.render_snapshot_shaped(snapshot, viewport, metrics, direction)?;
        let layout = ShmBufferLayout::new(frame.width, frame.height, format)?;
        let bytes = layout.encode_frame(&frame)?;
        Ok((frame, layout, bytes))
    }
}

/// A tiny utility for drawing a renderer-independent solid frame in diagnostics.
pub fn terminal_canvas_color() -> Color {
    TerminalPalette::dark().terminal_background
}

/// 35% of `top` over `bottom`.
fn mix(top: u8, bottom: u8) -> u8 {
    ((u32::from(top) * 35 + u32::from(bottom) * 65) / 100) as u8
}
