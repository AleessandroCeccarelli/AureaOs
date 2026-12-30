// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland-owned buffer-use lifecycle and consumer lease identities.

mod accounting;
mod identity;
mod limits;
mod record;
mod registry;

pub use accounting::BufferUseAccountingError;
pub(crate) use accounting::{BufferUseAccounting, BufferUseReservation, BufferUseResource};
pub use identity::{BufferUseConsumer, BufferUseLease};
pub(crate) use identity::{BufferUseId, ConsumerDomain, ConsumerLeaseId};
pub use limits::BufferUseLimits;
pub(crate) use record::{BufferUseRecord, BufferUseRecordError};
pub(crate) use registry::{
    BufferUseRegistry, BufferUseRegistryError, BufferUseTransition, PreparedBufferUse,
    PreparedBufferUseTransition,
};
