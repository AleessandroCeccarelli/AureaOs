// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private session backend implementations.
//!
//! Backend handles remain inside this module tree. The public Aurea Session
//! API exposes only backend-neutral session events and device tokens.

mod libseat;

pub(super) use libseat::{LibseatBackend, LibseatDevice};
