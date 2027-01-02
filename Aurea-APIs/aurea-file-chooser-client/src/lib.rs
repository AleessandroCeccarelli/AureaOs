// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Asking the user for a file, for every AureaOS application.
//!
//! An application describes what it can open ([`OpenRequest`]) and the
//! system shows its own file chooser through the standard XDG
//! `org.freedesktop.portal.FileChooser` portal. The application never shows
//! a chooser of its own and never browses the disk: it only receives the
//! path the user picked. The call waits for the user, so make it from a
//! worker thread, never from the interface thread.

mod chooser;
mod error;
mod request;
mod uri;

pub use chooser::{Choice, FileChooser, PortalFileChooser};
pub use error::ChooserError;
pub use request::{Filter, OpenRequest};
pub use uri::file_uri_to_path;
