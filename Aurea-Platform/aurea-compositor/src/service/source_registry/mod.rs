// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Controlled owner-thread registration for compositor domain sources.

mod error;
mod id;
mod registry;

pub use error::CompositorSourceRegistryError;
pub use id::CompositorSourceId;
pub use registry::CompositorSourceControl;
pub(super) use registry::SourceRegistry;
