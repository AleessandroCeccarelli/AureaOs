// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated D-Bus adapter for the session appearance authority.

mod access;
mod interface;
mod quota;

pub(crate) use interface::AppearanceInterface;
