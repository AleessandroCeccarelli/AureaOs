// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable surface commit values, separate from protocol request dispatch.

mod attachment;
mod damage;
mod manager;
mod offset;
mod region;
mod registry;
mod snapshot;
mod transaction;

pub(in crate::core) use attachment::BufferAttachmentDelta;
pub(in crate::core) use damage::{PendingSurfaceDamage, SurfaceDamage};
pub(in crate::core) use manager::{SurfaceCommitBufferChange, SurfaceCommitManager};
pub(in crate::core) use offset::{PendingBufferOffset, SurfaceBufferOffset};
pub(in crate::core) use region::SurfaceRegionDelta;
pub(in crate::core) use registry::SurfaceCommitRegistry;
pub(in crate::core) use snapshot::SurfaceCommitSnapshot;
pub(in crate::core) use transaction::SurfaceCommitTransaction;
