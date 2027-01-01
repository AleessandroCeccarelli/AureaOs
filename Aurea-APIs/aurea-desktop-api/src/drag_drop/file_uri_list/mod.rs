// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe, bounded file URL payloads for interoperable drag-and-drop.

mod error;
mod reader;
mod uri_list;

pub use error::FileUriListError;
pub use reader::FileUriListReader;
pub use uri_list::{
    FILE_URI_LIST_MIME, FileUriList, MAX_FILE_URI_LIST_BYTES, MAX_FILE_URI_LIST_ENTRIES,
};
