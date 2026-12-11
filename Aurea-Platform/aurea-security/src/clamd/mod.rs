// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD protocol adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private ClamD protocol implementation. Never expose this module to apps.

mod client;
mod protocol;

pub use client::{ClamdClient, ClamdClientError, ScanObjectResolver};
pub use protocol::ClamdProtocolError;
