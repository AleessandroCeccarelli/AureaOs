// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_region protocol state, isolated from surface commit state.

mod accounting;
mod dispatch;
mod manager;
mod operation;
mod rectangle;
mod resource;

pub use operation::RegionOperation;
pub use rectangle::RegionRectangle;
pub use resource::RegionObjectData;
pub(super) use resource::RegionSnapshot;

pub(super) use accounting::{
    RegionAccounting, RegionAccountingError, RegionObjectReservation,
    RegionSnapshotReservation,
};
pub(super) use manager::RegionManager;
