// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compile-time proof that a host can route the data-device objects with the
//! public macro and trait, without any toolkit.

use crate::{ClipboardHost, WaylandClipboardClient, delegate_aurea_clipboard};

struct Host {
    clipboard: Option<WaylandClipboardClient>,
}

impl ClipboardHost for Host {
    fn clipboard_client(&mut self) -> Option<&mut WaylandClipboardClient> {
        self.clipboard.as_mut()
    }
}

delegate_aurea_clipboard!(Host);

#[test]
fn host_without_client_reports_unavailable() {
    let mut host = Host { clipboard: None };
    assert!(host.clipboard_client().is_none());
}
