// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable surface commit values, separate from protocol request dispatch.

mod attachment;
mod damage;
mod damage_accounting;
mod manager;
mod offset;
mod region;
mod registry;
mod scale;
mod snapshot;
mod transaction;
mod transform;

pub(in crate::core) use attachment::BufferAttachmentDelta;
pub(in crate::core) use damage::PendingSurfaceDamage;
pub use damage::{DamageRectangle, SurfaceDamage};
pub(in crate::core) use damage_accounting::{SurfaceDamageAccounting, SurfaceDamageReservation};
pub(in crate::core) use manager::{
    PreparedCachedPromotion, PreparedSurfaceCommit, SurfaceCommitBufferChange, SurfaceCommitError,
    SurfaceCommitManager,
};
pub(in crate::core) use offset::PendingBufferOffset;
pub use offset::SurfaceBufferOffset;
pub(in crate::core) use region::SurfaceRegionDelta;
pub(in crate::core) use registry::SurfaceCommitRegistry;
pub use scale::SurfaceBufferScale;
pub use snapshot::SurfaceCommitSnapshot;
pub(in crate::core) use transaction::SurfaceCommitTransaction;
pub use transform::SurfaceBufferTransform;
