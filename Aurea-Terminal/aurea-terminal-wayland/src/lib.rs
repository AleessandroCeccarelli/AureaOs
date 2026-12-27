// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Wayland Presentation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland presentation boundary for Aurea Terminal.
//!
//! This crate is the only Terminal layer allowed to depend on a Wayland client
//! library. It speaks the standard protocols directly through `wayland-client`
//! and `wayland-protocols`; it uses no client toolkit. The application
//! controller and terminal runtime must remain independent from Wayland client
//! implementation details.
//!
//! The native window lifecycle, input adapters and renderer are deliberately
//! split into modules as they are implemented. The host owns the xdg-shell window, SHM buffers,
//! keyboard (xkbcommon, key repeat), pointer and buffer scale; AureaOS owns the
//! visual system and rendering.

/// Stable desktop application identifier used by the native Wayland toplevel.
pub const APPLICATION_ID: &str = "org.aureaos.Terminal";

/// Initial logical window width in surface-independent UI units.
pub const DEFAULT_WINDOW_WIDTH: u32 = 960;

/// Initial logical window height in surface-independent UI units.
pub const DEFAULT_WINDOW_HEIGHT: u32 = 640;

/// Minimum logical window width accepted by the Terminal presentation.
pub const MIN_WINDOW_WIDTH: u32 = 560;

/// Minimum logical window height accepted by the Terminal presentation.
pub const MIN_WINDOW_HEIGHT: u32 = 360;

/// User-facing window title before a shell reports a more specific title.
pub const DEFAULT_WINDOW_TITLE: &str = "Aurea Terminal";

/// HiDPI-aware logical and physical window geometry.
pub mod color_schemes;
pub mod geometry;
/// Semantic Fluent-inspired visual tokens for the Terminal presentation.
pub mod theme;

pub use geometry::{LogicalSize, PhysicalSize, TerminalGridSize};
pub use theme::{Color, MotionTokens, TerminalAppearance, TerminalPalette, WindowMaterials};

/// Fluent-inspired window regions, spacing and menu order.
pub mod layout;

pub use layout::{ChromeMetrics, ContentAllocation, MenuGroup, WindowRegions};

/// Immutable terminal-cell draw plan for the AureaOS renderer.
pub mod render_plan;

pub use render_plan::{RenderCell, RenderRow, RenderViewport, TerminalRenderPlan};

/// Bounded CPU renderer and font-backend contract for terminal surfaces.
pub mod chrome;

pub(crate) mod labels;

pub mod dropdown;

pub mod overlay;

pub mod links;

pub mod match_overlay;

pub mod notify;

pub mod selection_overlay;

pub mod software_renderer;

pub use software_renderer::{
    GlyphBitmap, GlyphPixelFormat, GlyphRasterizer, MAX_GLYPH_BYTES, MAX_RENDER_BYTES, RenderError,
    RenderMetrics, SoftwareFrame, SoftwareRenderer,
};

/// Aurea-owned row/run contract between terminal cells and font backends.
pub mod text_layout;

pub use text_layout::{
    MAX_SHAPED_GLYPHS, MAX_SHAPED_RUN_BYTES, MAX_TEXT_RUN_BYTES, MAX_TEXT_RUN_CELLS,
    PositionedGlyph, ShapedTextRun, TextDirection, TextRun, TextRunCell, TextRunError,
    TextRunStyle, TextShaper, TextShaperError, build_text_runs,
};

/// Bounded SHM buffer layout, release tracking and frame scheduling.
pub mod shm_buffer;

pub use shm_buffer::{
    BufferError, BufferLease, FrameScheduler, MAX_BUFFER_SLOTS, ShmBufferLayout, ShmBufferPool,
    ShmPixelFormat,
};

/// End-to-end snapshot-to-CPU-frame-to-SHM conversion pipeline.
pub mod frame_pipeline;

pub use frame_pipeline::{FramePipelineError, TerminalFramePipeline, terminal_canvas_color};

/// Private font adapter: HarfRust shaping, Skrifa metrics and Swash rasterization.
pub mod font_backend;

/// Pure translation of keys, pointer positions, clicks and wheel input.
pub mod input;

/// Display-independent controller: sessions, input, selection and painting.
pub mod view;

/// Native Wayland host and capability-aware application entry points.
pub mod host;
