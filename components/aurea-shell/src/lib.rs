// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell lifecycle and event coordination for AureaOS.

pub mod app;
mod input_method;
mod emoji_recents_store;
pub mod config;
pub mod desktop;
pub mod dispatcher;
pub mod error;
pub mod event;
pub mod event_bus;
pub mod runtime;
pub mod locale_preferences_store;
pub mod session;
pub mod state;
