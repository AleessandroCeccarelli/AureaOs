// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the compositor calls to observe and read the selection.

use std::{io, os::fd::AsFd, os::unix::net::UnixStream};

use wayland_server::Resource;

use crate::core::WaylandCoreState;

use super::{
    selection::{SelectionEvent, SelectionInfo},
    source::SourceObjectData,
};

impl WaylandCoreState {
    /// Who owns the selection and what it offers, if anything.
    pub fn selection_info(&self) -> Option<SelectionInfo> {
        let source = self
            .data_device
            .selection
            .source
            .as_ref()
            .filter(|source| source.is_alive())?;
        let data = source.data::<SourceObjectData>()?;
        Some(SelectionInfo {
            owner: data.owner.clone(),
            mimes: data.mimes(),
            generation: self.data_device.selection.generation,
        })
    }

    /// Transfers the selection changes since the last call, oldest first, to
    /// the Clipboard service.
    pub fn take_selection_events(&mut self) -> Vec<SelectionEvent> {
        self.data_device.events.drain()
    }

    /// Asks the selection's owner for `mime` and returns the end to read it
    /// from. The owner writes when its client next runs, so read from a
    /// worker thread with a timeout, never from the compositor loop. The
    /// caller decides which mime types it may read and how much it keeps.
    pub fn read_selection(&mut self, mime: &str) -> io::Result<UnixStream> {
        let source = self
            .data_device
            .selection
            .source
            .as_ref()
            .filter(|source| source.is_alive())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no selection"))?;
        let offered = source
            .data::<SourceObjectData>()
            .is_some_and(|data| data.offers(mime));
        if !offered {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the selection does not offer that mime type",
            ));
        }
        let (reader, writer) = UnixStream::pair()?;
        source.send(mime.to_owned(), writer.as_fd());
        Ok(reader)
    }
}
