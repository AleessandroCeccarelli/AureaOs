// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Narrow adapters between compositor output and Display-owned frame resources.

mod upload_manager;

pub(crate) use upload_manager::CompositorFrameUploadManager;
