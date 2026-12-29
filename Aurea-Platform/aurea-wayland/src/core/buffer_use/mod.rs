// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland-owned buffer-use lifecycle and consumer lease identities.

mod identity;

pub(crate) use identity::{BufferUseId, ConsumerDomain, ConsumerLeaseId};
