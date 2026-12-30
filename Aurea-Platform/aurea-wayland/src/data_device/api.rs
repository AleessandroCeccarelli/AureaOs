// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the compositor calls to observe and read the selection.

use std::{io, os::fd::AsFd, os::unix::net::UnixStream};

use wayland_server::{Resource, protocol::wl_surface::WlSurface};

use crate::core::WaylandCoreState;

use super::{
    selection::{SelectionEvent, SelectionInfo},
    source::SourceObjectData,
};

impl WaylandCoreState {
    /// Returns the active client-provided drag icon surface for compositor
    /// overlay rendering, when a drag source supplied one.
    pub fn active_drag_icon_surface(&self) -> Option<WlSurface> {
        self.data_device.drag_drop.icon_surface()
    }

    /// Returns the last committed buffer state for the active drag icon.
    pub fn active_drag_icon_snapshot(&self) -> Option<crate::SurfaceCommitSnapshot> {
        let surface = self.active_drag_icon_surface()?;
        self.committed_surface_snapshot(&crate::WaylandSurfaceId::from_resource(&surface))
    }

    /// Display-global coordinates for the active drag icon overlay.
    pub fn active_drag_icon_position(&self) -> Option<(f64, f64)> {
        self.data_device.drag_drop.pointer_position()
    }

    /// Returns one coherent surface/content/position snapshot for the drag overlay.
    pub fn active_drag_visual(&self) -> Option<super::drag_drop::DragIconSnapshot> {
        let surface = self.active_drag_icon_surface()?;
        let (x, y) = self.active_drag_icon_position()?;
        let content = self.active_drag_icon_snapshot()?;
        Some(super::drag_drop::DragIconSnapshot {
            surface,
            content,
            x,
            y,
        })
    }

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
