// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the bridge needs from the Wayland side.

use std::{io, os::unix::net::UnixStream};

use aurea_wayland::{SelectionEvent, WaylandCoreState};

/// The state of the selection after a run of changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionChange {
    /// An application copied something that offers these types.
    Set { mimes: Vec<String> },
    /// The selection is empty.
    Cleared,
}

/// The selection as the compositor sees it. A trait so the bridge's rules can
/// be exercised without a live Wayland connection.
pub trait SelectionPort {
    /// The net change since the last call, if there was one. Several changes
    /// in one turn collapse into the last: the earlier owners can no longer
    /// be read anyway.
    fn take_selection_change(&mut self) -> Option<SelectionChange>;

    /// Asks the owner for `mime` and returns the end to read it from.
    fn read_selection(&mut self, mime: &str) -> io::Result<UnixStream>;
}

impl SelectionPort for WaylandCoreState {
    fn take_selection_change(&mut self) -> Option<SelectionChange> {
        match self.take_selection_events().pop()? {
            SelectionEvent::Changed { mimes, .. } => Some(SelectionChange::Set { mimes }),
            SelectionEvent::Cleared { .. } => Some(SelectionChange::Cleared),
        }
    }

    fn read_selection(&mut self, mime: &str) -> io::Result<UnixStream> {
        WaylandCoreState::read_selection(self, mime)
    }
}
