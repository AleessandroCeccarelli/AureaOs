// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod batch;
mod entry;
mod manager;
mod registry;
mod registry_error;
mod registry_manager;

pub(crate) use batch::DisplayActiveOwnerSet;
pub(crate) use manager::{DisplayOwnerCollectionError, DisplayOwnerCollectionManager};
pub(crate) use registry::DisplayDeviceOwnerRegistry;
pub(crate) use registry_error::DisplayOwnerRegistryDuplicate;
pub(crate) use registry_manager::DisplayOwnerRegistryManager;
