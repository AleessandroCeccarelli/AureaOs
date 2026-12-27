// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation-target identity and ownership registry.

mod id;
mod registry;

pub use id::KmsPresentationTargetId;
pub(crate) use registry::KmsPresentationTargetRegistry;
