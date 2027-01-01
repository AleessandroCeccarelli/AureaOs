// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

//! Painting that every AureaOS application needs, with no window and no
//! compositor: a [`Canvas`] over a frame of premultiplied BGRA pixels (the
//! frame of `aurea-app-window`) with shapes and clipping, and a [`TextFace`]
//! that shapes text with HarfRust and draws it with Swash.
//!
//! Positions and sizes are logical pixels (`f32`, so a 1 px line on a
//! 1.5x screen can sit between two device pixels); the canvas multiplies by
//! the whole-number device scale. Colours come from the AureaOS theme tokens
//! (`aurea-human-interfaces`), never from this crate.

mod canvas;
mod color;
mod rect;
mod text;
mod text_error;
mod text_face;

pub use canvas::Canvas;
pub use color::Color;
pub use rect::{Radii, Rect};
pub use text::{TextFace, TextRunManager};
pub use text_error::TextError;
