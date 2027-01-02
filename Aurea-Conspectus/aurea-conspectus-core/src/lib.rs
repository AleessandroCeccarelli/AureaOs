// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation-independent core of Conspectus, the AureaOS viewer for
//! images, plain text and (through a separate backend) PDF documents.
//!
//! The crate owns no window, no renderer and no printer: it decides what a
//! file is, what the user is looking at (page, zoom, rotation) and what a
//! print request means. Presentation and the PDF/print back ends build on it.

mod detect;
mod error;
mod image_document;
mod image_page;
mod kind;
mod page_range;
mod page_source;
mod print;
mod rotation;
mod text_document;
mod view;
mod zoom;

pub use detect::detect_kind;
pub use error::DocumentError;
pub use image_document::ImageDocument;
pub use kind::DocumentKind;
pub use page_range::{PageRange, PageRangeError};
pub use page_source::{
    MAX_RENDER_PIXELS, MAX_RENDER_SIDE, PageSource, RasterPage, RenderError, render_dimensions,
};
pub use print::{Orientation, PaperSize, PrintError, PrintScale, PrintSettings};
pub use rotation::Rotation;
pub use text_document::{MAX_TEXT_BYTES, TextDocument};
pub use view::{PageSize, ViewState, Viewport};
pub use zoom::{MAX_ZOOM, MIN_ZOOM, ZoomMode};
