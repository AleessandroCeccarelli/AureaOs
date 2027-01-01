// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock domain coordination within the Shell runtime.

mod favorites;
mod preferences;

pub(super) use favorites::DockFavoritesManager;
pub(super) use preferences::DockPreferencesManager;
