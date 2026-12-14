// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Audio status provider boundary and PipeWire session-socket adapter.

mod pipewire;

pub use pipewire::{AudioServiceMonitor, AudioServiceStatus};
