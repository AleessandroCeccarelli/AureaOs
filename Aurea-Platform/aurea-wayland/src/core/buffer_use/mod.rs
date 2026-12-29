// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland-owned buffer-use lifecycle and consumer lease identities.

mod identity;
mod record;

pub(crate) use identity::{BufferUseId, ConsumerDomain, ConsumerLeaseId};
pub(crate) use record::{BufferUseRecord, BufferUseRecordError};
