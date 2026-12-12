// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Local Storage Implementation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private filesystem adapter for the backend-neutral Aurea Storage API.

mod backend;

pub use backend::LocalStorageBackend;
