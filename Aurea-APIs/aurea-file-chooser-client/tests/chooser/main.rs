// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The client through its public API: address parsing and the portal
//! conversation against a fake portal on a private bus (skipped when
//! `dbus-daemon` is not installed).

mod portal;
mod request;
mod uri;
