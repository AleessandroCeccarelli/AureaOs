// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Central appearance policy domain.

mod manager;
mod preferences_store;
mod store;

pub use manager::AppearanceManager;
pub(crate) use store::TypographyPreferencesStore;
