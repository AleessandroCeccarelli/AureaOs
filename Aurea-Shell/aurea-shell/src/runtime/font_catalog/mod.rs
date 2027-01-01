// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned font catalog invalidation and refresh lifecycle.

mod manager;

pub(crate) use manager::FontCatalogMonitor;
