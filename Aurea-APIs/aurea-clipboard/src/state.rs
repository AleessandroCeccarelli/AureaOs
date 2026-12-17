// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private clipboard state and ownership records.

use std::collections::HashMap;
use std::sync::Arc;

use aurea_desktop_api::clipboard::{
    ClipboardClientId, ClipboardContentClassification, ClipboardOffer, ClipboardOfferId,
    ClipboardPermission, ClipboardWriteSource,
};

#[derive(Clone, Copy)]
pub(super) struct ClientPermissions {
    pub(super) read: ClipboardPermission,
    pub(super) write: ClipboardPermission,
}

pub(super) struct ActiveOffer {
    pub(super) id: ClipboardOfferId,
    pub(super) owner: Option<ClipboardClientId>,
    pub(super) metadata: ClipboardOffer,
    // Consumed by the history capture worker when that pipeline is integrated.
    #[expect(
        dead_code,
        reason = "Content classification is retained for the planned privacy-gated history capture pipeline."
    )]
    pub(super) classification: ClipboardContentClassification,
    pub(super) source: Arc<dyn ClipboardWriteSource>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) active: Option<ActiveOffer>,
    pub(super) read_permission: ClipboardPermission,
    pub(super) write_permission: ClipboardPermission,
    pub(super) clients: HashMap<ClipboardClientId, ClientPermissions>,
}
