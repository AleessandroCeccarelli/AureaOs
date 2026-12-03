// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell lifecycle and event coordination for AureaOS.

pub mod app;
pub mod config;
pub mod desktop;
pub mod dispatcher;
pub mod error;
pub mod event;
pub mod event_bus;
mod power_actions;
pub mod runtime;
pub mod session;
pub mod state;
