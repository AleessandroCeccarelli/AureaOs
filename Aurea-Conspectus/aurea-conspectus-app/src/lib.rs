// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Conspectus window: opens a document and shows it with the AureaOS
//! window model. The parts that need no window are plain library code with
//! tests of their own: [`PageView`] (pages, scrolling, zoom), [`RenderWorker`]
//! (pages drawn off the interface thread) and [`command_for`] (keys).

mod app;
pub mod bar;
mod card;
mod command;
mod convert;
mod document;
mod opening;
mod page_view;
mod palette;
mod print_card;
mod printing;
mod text;
mod worker;

pub use app::ConspectusApp;
pub use card::{PasswordAction, PasswordCard};
pub use command::{Command, command_for};
pub use convert::{Conversion, Converter};
pub use document::{Opened, Outcome, open, open_bytes, open_with_password, text_for};
pub use page_view::PageView;
pub use palette::{MISSING as MISSING_COLOR, Palette};
pub use print_card::{Field, PrintAction, PrintCard};
pub use printing::Printing;
pub use text::{CatalogFeed, FontFeed, Typography};
pub use worker::{RenderWorker, Rendered};
