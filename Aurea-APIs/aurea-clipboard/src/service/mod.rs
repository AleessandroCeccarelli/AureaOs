// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard session service split by policy and lifecycle responsibility.

mod events;
mod history;
mod history_curation;
mod native_history;
mod offers;
mod permissions;
mod provider;
mod transfers;
