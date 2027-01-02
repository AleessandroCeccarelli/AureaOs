// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The IPP wire format (RFC 8010/8011): just enough to list printers, send a
//! job and follow it.

mod decode;
mod encode;
mod tag;
mod value;

pub use decode::{Response, parse_response};
pub use encode::RequestBuilder;
pub use tag::{GroupTag, Operation, ValueTag, is_success};
pub use value::{Attribute, Group, Value};
