// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Serialized coordination of per-device output publication.

mod manager;
mod outcome;

pub(crate) use manager::publish_complete_topology_additions;
pub(crate) use outcome::{
    DisplayTopologyPublicationCommit, DisplayTopologyPublicationError,
};
