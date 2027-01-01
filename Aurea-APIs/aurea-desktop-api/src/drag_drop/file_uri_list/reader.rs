// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io::{self, Read};

use super::uri_list::{FILE_URI_LIST_MIME, FileUriList, MAX_FILE_URI_LIST_BYTES};
use crate::drag_drop::DragDataReader;

/// Bounded reader for a dropped `text/uri-list` representation.
#[derive(Debug, Default)]
pub struct FileUriListReader {
    received: Option<FileUriList>,
}

impl FileUriListReader {
    pub const fn new() -> Self {
        Self { received: None }
    }

    pub fn file_uri_list(&self) -> Option<&FileUriList> {
        self.received.as_ref()
    }
}

impl DragDataReader for FileUriListReader {
    fn mime_type(&self) -> &str {
        FILE_URI_LIST_MIME
    }

    fn read_to(&mut self, reader: &mut dyn Read) -> io::Result<()> {
        self.received = None;
        let mut bytes = Vec::new();
        reader
            .take((MAX_FILE_URI_LIST_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_FILE_URI_LIST_BYTES {
            return Err(invalid_data(super::FileUriListError::TooLarge));
        }
        self.received = Some(FileUriList::parse(&bytes).map_err(invalid_data)?);
        Ok(())
    }
}

fn invalid_data(error: super::FileUriListError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}
