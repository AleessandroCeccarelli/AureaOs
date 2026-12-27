// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable surface commit values, separate from protocol request dispatch.

mod attachment;
mod damage;
mod manager;
mod offset;
mod registry;
mod snapshot;
mod transaction;

pub(super) use attachment::BufferAttachmentDelta;
pub(super) use damage::{PendingSurfaceDamage, SurfaceDamage};
pub(super) use manager::{SurfaceCommitBufferChange, SurfaceCommitManager};
pub(super) use offset::{PendingBufferOffset, SurfaceBufferOffset};
pub(super) use registry::SurfaceCommitRegistry;
pub(super) use snapshot::SurfaceCommitSnapshot;
pub(super) use transaction::SurfaceCommitTransaction;
