// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard history engine boundaries.

#![expect(
    dead_code,
    reason = "History policy and storage contracts are intentionally staged until the capture worker and durable backend are integrated."
)]
//!
//! The live Wayland selection provider remains independent from retained
//! history. Capture workers materialize eligible representations and hand
//! complete entries to a storage adapter through the transactional contract.
//! No concrete database backend is selected in this module.

mod policy;
mod store;
