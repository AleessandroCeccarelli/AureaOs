// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GPU-resident backdrop capture and material preparation.

#[path = "backdrop/mod.rs"]
mod implementation;

pub use implementation::{
    BackdropMaterial, BackdropMaterialKind, GlesBackdropManager, GlesBackdropTargetError,
};
