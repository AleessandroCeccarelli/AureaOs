// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology ownership, separate from per-device resources.

mod manager;

pub(crate) use manager::{DisplayTopologyBatchError, DisplayTopologyOwner};
