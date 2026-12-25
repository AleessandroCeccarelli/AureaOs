// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular Udev discovery inventory and deferred-change ownership.

mod change_queue;
mod entry;
mod manager;

pub(super) use manager::DeviceInventoryManager;
