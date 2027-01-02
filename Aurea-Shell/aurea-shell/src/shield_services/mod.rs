// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Shell integration
// Copyright (C) 2027 Alessandro Ceccarelli

//! Shell-owned lifecycle and runtime resources for Aurea Shield.

mod manager;
mod profile_configuration;
mod runtime_directory;
mod supervisor;

pub(super) use manager::ShieldServicesManager;

pub(super) use runtime_directory::ShieldRuntimeDirectory;
