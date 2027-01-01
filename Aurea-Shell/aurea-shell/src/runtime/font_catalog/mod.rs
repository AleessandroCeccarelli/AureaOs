// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned font catalog invalidation and refresh lifecycle.

mod manager;
mod memfd;

#[cfg(test)]
#[path = "../../../tests/unit/font_catalog/memfd_tests.rs"]
mod memfd_tests;

pub(crate) use manager::FontCatalogMonitor;
pub(crate) use memfd::FontDescriptorPreparer;
