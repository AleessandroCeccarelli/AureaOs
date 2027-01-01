// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared drag-and-drop contracts for AureaOS applications and shell services.

mod action;
mod event;
mod file_uri_list;
mod offer;
mod provider;
mod target;

pub use action::{DragAction, DragOperation};
pub use event::{DragEvent, DragPosition};
pub use file_uri_list::{
    FILE_URI_LIST_MIME, FileUriList, FileUriListError, FileUriListReader, MAX_FILE_URI_LIST_BYTES,
    MAX_FILE_URI_LIST_ENTRIES,
};
pub use offer::DragOffer;
pub use provider::{DragDataProvider, DragDataReader};
pub use target::DragDropTarget;
