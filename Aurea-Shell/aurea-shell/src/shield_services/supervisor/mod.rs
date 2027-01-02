// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield session supervisor module
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns serialized Shield preference and service lifecycle transitions.

mod manager;

pub(super) use manager::ShieldSupervisorHandle;
