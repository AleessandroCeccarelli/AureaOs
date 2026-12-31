// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod batch;
mod entry;
mod manager;

pub(crate) use batch::DisplayActiveOwnerSet;
pub(crate) use manager::{DisplayOwnerCollectionError, DisplayOwnerCollectionManager};
