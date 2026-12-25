// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native compositor reconstruction boundary.
//!
//! The former compositor implementation has been removed. Rebuild this crate
//! from AureaOS-owned Wayland, windowing, input, display, KMS and rendering
//! services. Keep protocol resources at the Wayland adapter boundary and keep
//! policy in the corresponding platform-neutral AureaOS services.
