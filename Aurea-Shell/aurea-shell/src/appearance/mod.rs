// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Central appearance coordination with isolated preference domains.

mod manager;
mod persistence;
mod preferences_store;
mod store;
mod theme;
mod typography;

pub use manager::AppearanceManager;
pub(crate) use store::TypographyPreferencesStore;
