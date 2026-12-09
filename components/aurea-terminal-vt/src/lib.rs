// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal VT Adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent VT protocol adapter.
//!
//! The upstream parser owns protocol state-machine bookkeeping. This crate
//! translates its callbacks into Aurea-owned actions; the screen model and
//! renderer remain separate consumers.

mod action;
mod parser;

pub use action::VtAction;
pub use parser::{VtInputError, VtParser, MAX_VT_BATCH_BYTES};
