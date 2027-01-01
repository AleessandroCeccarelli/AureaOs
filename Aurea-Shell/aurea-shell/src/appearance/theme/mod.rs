// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! User theme preference domain.

mod manager;
mod resolver;
mod store;

pub(crate) use manager::ThemeManager;
pub(crate) use store::ThemePreferenceStore;
