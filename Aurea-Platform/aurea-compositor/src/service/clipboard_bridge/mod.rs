// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The bridge between what applications copy and the Clipboard history.
//!
//! Applications copy through `wl_data_device`, so their data never enters the
//! Clipboard service by itself. The compositor sees every selection change and
//! hands it to the service as a history copy, under the user's rules:
//!
//! - nothing is read while history keeps nothing;
//! - a selection marked sensitive (a password manager's hint) is never read;
//! - only the types history retains are requested from the owner;
//! - the owner's data is read from the history worker thread, with an idle
//!   timeout and the size limits of the history policy, never from the
//!   compositor loop.
//!
//! - `port`: what the bridge needs from the Wayland side
//! - `stream_source`: the lease the history worker reads from
//! - `bridge`: the decision for each selection change

mod bridge;
mod port;
mod stream_source;

pub use bridge::{ClipboardBridge, SelectionOutcome};
pub use port::{SelectionChange, SelectionPort};
pub use stream_source::{SELECTION_READ_IDLE_TIMEOUT, SelectionStreamSource};
