// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard history engine boundaries.
//!
//! The live Wayland selection provider remains independent from retained
//! history. Capture workers materialize eligible representations and hand
//! complete entries to a storage adapter through the transactional contract.
//! No concrete database backend is selected in this module.

mod policy;
mod store;

pub(super) use policy::EffectiveHistoryPolicy;
pub(super) use store::{
    ClipboardHistoryStore, HistoryRecovery, HistoryRepresentation, NewHistoryEntry,
};
