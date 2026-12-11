// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private clipboard state and ownership records.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use aurea_desktop_api::clipboard::{
    ClipboardClientId, ClipboardOffer, ClipboardOfferId, ClipboardPermission,
    ClipboardWriteSource,
};

use super::transfer::ActiveTransfer;

#[derive(Clone, Copy)]
struct ClientPermissions {
    read: ClipboardPermission,
    write: ClipboardPermission,
}

struct ActiveOffer {
    id: ClipboardOfferId,
    owner: Option<ClipboardClientId>,
    metadata: ClipboardOffer,
    source: Arc<dyn ClipboardWriteSource>,
}

#[derive(Default)]
struct State {
    active: Option<ActiveOffer>,
    read_permission: ClipboardPermission,
    write_permission: ClipboardPermission,
    clients: HashMap<ClipboardClientId, ClientPermissions>,
}

