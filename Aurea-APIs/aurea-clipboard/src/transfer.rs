// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private lifecycle tracking for asynchronous clipboard transfers.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aurea_desktop_api::clipboard::{
    ClipboardClientId, ClipboardError, ClipboardOfferId, ClipboardTransferSender,
};

struct ActiveTransfer {
    offer: ClipboardOfferId,
    client: Option<ClipboardClientId>,
    sender: ClipboardTransferSender,
}

struct ActiveTransferGuard {
    transfers: Arc<Mutex<HashMap<u64, ActiveTransfer>>>,
    id: u64,
}

impl Drop for ActiveTransferGuard {
    fn drop(&mut self) {
        self.transfers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.id);
    }
}

