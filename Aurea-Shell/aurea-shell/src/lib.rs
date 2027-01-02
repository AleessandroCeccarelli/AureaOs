// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell lifecycle and event coordination for AureaOS.

pub mod app;
pub mod appearance;
pub mod application_menu_bus;
pub mod clipboard_history;
pub mod clipboard_ipc;
pub mod config;
pub mod desktop;
pub mod dispatcher;
pub mod dock_preferences_store;
pub mod error;
pub mod event;
pub mod event_bus;
pub mod hardware_keys;
pub mod keyboard_layout_store;
pub mod locale_preferences_store;
pub mod notification_bus;
pub mod notification_center;
pub mod notification_settings;
pub mod notification_toasts;
pub mod permission_consent;
pub mod push_bus;
pub mod quick_sliders;
pub mod quick_tiles;
pub mod runtime;
pub mod session;
pub mod state;
pub mod system_permissions;
mod shield_services;
